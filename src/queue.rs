use crate::{
    clipboard, engine,
    handoff::Source,
    job::{self, Cancellation, Input, Output, Prepared},
    policy::{self, Limits, Recipe},
};
use rune::Pixels;
use std::{sync::Arc, time::Instant};

pub enum Phase {
    Waiting,
    Running(Cancellation),
    Failed(String),
    Ready(Box<Output>, Pixels),
}

pub struct Item {
    pub id: u64,
    pub name: String,
    pub source: Arc<Source>,
    pub phase: Phase,
    pub selected: bool,
    pub pinned: bool,
    pub locked: bool,
    pub used: bool,
    pub recipe: Recipe,
    pub started: Option<Instant>,
    pub batch: u64,
    pub revision: Option<isize>,
    pub automatic_return: bool,
    pub is_watch: bool,
    previous: Option<(Phase, Recipe)>,
    released: bool,
}

impl Item {
    pub fn pending(&self) -> bool {
        matches!(self.phase, Phase::Waiting | Phase::Running(_))
    }
    pub fn output(&self) -> Option<&Output> {
        if let Phase::Ready(o, _) = &self.phase {
            Some(o)
        } else {
            None
        }
    }
    fn cancel(&self) {
        if let Phase::Running(token) = &self.phase {
            token.stop();
        }
    }
    fn small(&self) -> bool {
        matches!(
            job::extension(&self.source.path).as_str(),
            "png" | "jpg" | "jpeg" | "webp"
        ) && self
            .source
            .path
            .metadata()
            .is_ok_and(|m| m.len() <= 12 * 1024 * 1024)
    }
    pub fn retry(&mut self, recipe: Recipe) {
        if matches!(self.phase, Phase::Running(_)) {
            return;
        }
        let old = std::mem::replace(&mut self.phase, Phase::Waiting);
        if matches!(old, Phase::Ready(..)) {
            self.previous = Some((old, self.recipe.clone()));
        }
        self.recipe = recipe;
        self.released = true;
        self.revision = None;
        self.used = false;
    }
    pub fn can_undo(&self) -> bool {
        self.previous.is_some() && !self.pending()
    }
    pub fn undo(&mut self) {
        if self.can_undo()
            && let Some((phase, recipe)) = self.previous.take()
        {
            self.previous = Some((
                std::mem::replace(&mut self.phase, phase),
                std::mem::replace(&mut self.recipe, recipe),
            ));
        }
    }
}

#[derive(Default)]
pub struct Queue {
    pub items: Vec<Item>,
    pub paused: bool,
    next_id: u64,
    removed: Vec<(usize, Item)>,
}
impl Queue {
    pub fn automatic(&mut self, on: bool) {
        self.paused = !on;
        if !on {
            for row in &mut self.items {
                row.released = false;
            }
        }
    }
    pub fn update_pending_limits(&mut self, old: &Recipe, next: &Recipe) {
        for item in &mut self.items {
            if !item.locked
                && item.selected
                && matches!(item.phase, Phase::Waiting | Phase::Failed(_))
            {
                if item.recipe.target == old.target {
                    item.recipe.target = next.target;
                }
                item.recipe.batch_limits = next.batch_limits.clone();
            }
        }
    }

    pub fn release_batch(&mut self) {
        // If only part of a paste was approved, it is no longer a complete
        // clipboard replacement. Split the waiting rows into a separate group
        // so they can be fitted and published without the unchecked files.
        let group: Vec<_> = self
            .items
            .iter()
            .filter(|r| r.selected && matches!(r.phase, Phase::Waiting) && !r.released)
            .map(|r| r.batch)
            .collect();
        if group.is_empty() {
            return;
        }
        let split = self.items.iter().any(|r| {
            group.contains(&r.batch)
                && (!r.selected || r.released || !matches!(r.phase, Phase::Waiting))
        }) || group.iter().any(|&b| b != group[0]);
        if split {
            self.next_id += 1;
        }
        for r in &mut self.items {
            if split && group.contains(&r.batch) {
                r.revision = None;
            }
            if r.selected && matches!(r.phase, Phase::Waiting) && !r.released {
                if split {
                    r.batch = self.next_id;
                }
                r.released = true;
            }
        }
    }
    pub fn held(&self) -> usize {
        self.items
            .iter()
            .filter(|r| {
                self.paused && r.selected && !r.released && matches!(r.phase, Phase::Waiting)
            })
            .count()
    }
    pub fn running(&self) -> bool {
        self.items
            .iter()
            .any(|i| matches!(i.phase, Phase::Running(_)))
    }
    pub fn available_bytes(&self) -> usize {
        clipboard::MAX_BUFFER
    }
    #[cfg(test)]
    pub fn add(&mut self, inputs: Vec<Input>, revision: Option<isize>) -> Result<(), &'static str> {
        self.enqueue(inputs, revision, Recipe::default(), false, false, false)
    }
    pub fn enqueue(
        &mut self,
        inputs: Vec<Input>,
        revision: Option<isize>,
        recipe: Recipe,
        background: bool,
        automatic_return: bool,
        watch: bool,
    ) -> Result<(), &'static str> {
        if inputs.is_empty() {
            return Ok(());
        }
        if inputs.len() + self.items.len() > clipboard::LIMIT
            || inputs.iter().map(Input::buffered).sum::<usize>() > self.available_bytes()
        {
            return Err(clipboard::FULL);
        }
        let batch = self.next_id + 1;
        let mut incoming = Vec::new();
        for input in inputs {
            self.next_id += 1;
            let id = self.next_id;
            let name = input.name(id);
            let source = Arc::new(Source::capture(input, id)?);
            incoming.push(Item {
                id,
                name,
                source,
                phase: Phase::Waiting,
                selected: !background,
                pinned: false,
                locked: false,
                used: false,
                recipe: recipe.clone(),
                started: None,
                previous: None,
                released: false,
                batch,
                revision,
                automatic_return,
                is_watch: watch,
            });
        }
        if !background {
            for item in &mut self.items {
                item.selected = false;
            }
        }
        self.items.extend(incoming);
        Ok(())
    }
    // A single bounded fast lane keeps a screenshot responsive during a long export.
    pub fn start_next(&mut self) -> Option<(u64, Arc<Source>, Cancellation)> {
        let mut active = self
            .items
            .iter()
            .filter(|r| matches!(r.phase, Phase::Running(_)));
        let fast_only = if let Some(r) = active.next() {
            if active.next().is_some()
                || !matches!(
                    job::extension(&r.source.path).as_str(),
                    "mov" | "mp4" | "m4v" | "pdf" | "mkv" | "webm"
                )
            {
                return None;
            }
            true
        } else {
            false
        };
        let row = self.items.iter_mut().find(|r| {
            matches!(r.phase, Phase::Waiting)
                && (!self.paused || r.released)
                && (!fast_only || r.small())
        })?;
        let token = Cancellation::default();
        row.phase = Phase::Running(token.clone());
        row.started = Some(Instant::now());
        Some((row.id, row.source.clone(), token))
    }
    pub fn finish(&mut self, id: u64, result: Result<Prepared, String>) -> Option<isize> {
        let row = self
            .items
            .iter_mut()
            .find(|r| r.id == id && matches!(r.phase, Phase::Running(_)))?;
        let batch = row.batch;
        let revision = row.revision;
        let auto = row.automatic_return;
        match result.and_then(|p| {
            row.source.verify()?;
            p.commit()
        }) {
            Ok((out, thumbnail)) => {
                let pixels = Pixels::from_rgba(engine::SIDE as u32, engine::SIDE as u32, thumbnail);
                row.phase = Phase::Ready(Box::new(out), pixels);
            }
            Err(e) => row.phase = Phase::Failed(e),
        }
        if self
            .items
            .iter()
            .filter(|r| r.batch == batch)
            .all(|r| r.output().is_some_and(|out| !out.needs_review()) && r.revision == revision)
            && (auto
                || self
                    .items
                    .iter()
                    .any(|r| r.batch == batch && r.output().is_some_and(|o| o.after < o.before)))
        {
            revision
        } else {
            None
        }
    }
    pub fn remove(&mut self, id: u64) {
        if let Some(idx) = self.items.iter().position(|r| r.id == id) {
            let mut row = self.items.remove(idx);
            row.cancel();
            for other in &mut self.items {
                if other.batch == row.batch {
                    other.revision = None;
                }
            }
            self.removed.clear();
            row.revision = None;
            if !row.pending() {
                self.removed.push((idx, row));
            }
        }
    }
    pub fn cancel_all(&mut self) {
        for r in &mut self.items {
            r.cancel();
            r.revision = None;
        }
        self.items.retain(|r| !r.pending());
    }
    pub fn clear(&mut self) {
        self.removed.clear();
        let mut keep = Vec::new();
        for (idx, mut row) in self.items.drain(..).enumerate() {
            row.revision = None;
            if row.pinned {
                keep.push(row);
                continue;
            }
            row.cancel();
            row.revision = None;
            if !row.pending() {
                self.removed.push((idx, row));
            }
        }
        self.items = keep;
    }
    pub fn can_restore(&self) -> bool {
        !self.removed.is_empty() && self.items.len() + self.removed.len() <= clipboard::LIMIT
    }
    pub fn restore(&mut self) {
        if !self.can_restore() {
            return;
        }
        for (idx, mut row) in self.removed.drain(..) {
            row.selected = false;
            self.items.insert(idx.min(self.items.len()), row);
        }
    }
    pub fn row(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|r| r.id == id)
    }
    pub fn selected(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.items.iter().filter(|r| r.selected)
    }
    pub fn ready(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.selected().filter(|r| r.output().is_some())
    }
    pub fn ids(&self, partial: bool) -> Vec<u64> {
        self.selected()
            .filter(|r| !partial || r.output().is_some())
            .map(|r| r.id)
            .collect()
    }
    pub fn bytes(&self) -> usize {
        self.ready().filter_map(Item::output).map(|o| o.after).sum()
    }
    pub fn check(&self, ids: &[u64], limits: &Limits) -> Result<Vec<&Output>, String> {
        if ids.is_empty() {
            return Err("Choose files to attach".into());
        }
        if limits.max_files > 0 && ids.len() > limits.max_files {
            return Err(format!("Select at most {} files", limits.max_files));
        }
        let mut outputs = Vec::new();
        let mut total = 0usize;
        for id in ids {
            let row = self
                .items
                .iter()
                .find(|i| i.id == *id)
                .ok_or("Selection changed. Try again.")?;
            let out = row
                .output()
                .ok_or("Wait for every file or choose ready items")?;
            let ext = job::extension(&out.path);
            if !limits.accepts(&ext) {
                return Err(format!("{} isn't permitted here", ext.to_uppercase()));
            }
            let cap = policy::strictest(limits.each(), row.recipe.target);
            if cap > 0 && out.after > cap {
                return Err(format!(
                    "{} over per-file limit",
                    limits.display(out.after - cap)
                ));
            }
            total += out.after;
            outputs.push(out);
        }
        if limits.combined() > 0 && total > limits.combined() {
            return Err(format!(
                "{} over total",
                limits.display(total - limits.combined())
            ));
        }
        Ok(outputs)
    }
    pub fn settle(&mut self, id: u64) -> Result<bool, String> {
        let Some(row) = self.items.iter().find(|r| r.id == id) else {
            return Ok(false);
        };
        let batch = row.batch;
        let limits = row.recipe.batch_limits.clone();
        let group: Vec<_> = self.items.iter().filter(|r| r.batch == batch).collect();
        if group.iter().any(|r| r.output().is_none()) {
            return Ok(false);
        }
        if limits.total == 0 {
            return Ok(true);
        }
        let ids = group.iter().map(|r| r.id).collect::<Vec<_>>();
        if self.fit_ids(&limits, &ids)? > 0 {
            return Ok(false);
        }
        self.check(&ids, &limits)?;
        for row in &mut self.items {
            if row.batch == batch
                && row.source.from_drop
                && !row.recipe.temporary
                && let Phase::Ready(output, _) = &mut row.phase
            {
                output.save_verified(&row.source, &row.recipe)?;
            }
        }
        Ok(true)
    }
    pub fn fit(&mut self, limits: &Limits) -> Result<usize, String> {
        self.fit_ids(limits, &self.ids(false))
    }
    pub fn fit_ids(&mut self, limits: &Limits, ids: &[u64]) -> Result<usize, String> {
        let mut sizes = Vec::new();
        for r in self.items.iter().filter(|row| ids.contains(&row.id)) {
            let out = r.output().ok_or("Finish the selection first")?;
            sizes.push((
                out.after,
                r.locked,
                policy::strictest(limits.each(), r.recipe.target),
            ));
        }
        let caps = policy::allocate(&sizes, limits.combined())?;
        let mut jobs = 0;
        for (row, cap) in self
            .items
            .iter_mut()
            .filter(|r| ids.contains(&r.id))
            .zip(caps)
        {
            if row.output().is_some_and(|o| o.after > cap) {
                let mut recipe = row.recipe.clone();
                recipe.target = cap;
                let revision = row.revision;
                row.retry(recipe);
                row.revision = revision;
                jobs += 1;
            }
        }
        Ok(jobs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Input {
        Input::Image(vec![1, 2, 3])
    }

    #[test]
    fn accepts_while_active_and_cancels_without_losing_order() {
        let mut queue = Queue::default();
        queue.add(vec![sample(), sample()], None).unwrap();
        let (first, _, token) = queue.start_next().unwrap();
        queue.add(vec![sample()], None).unwrap();
        assert!(queue.start_next().is_none());
        queue.remove(2);
        assert!(!token.stopped());
        queue.remove(first);
        assert!(token.stopped());
        let (last, _, _) = queue.start_next().unwrap();
        assert_eq!(last, 3);
        assert_eq!(queue.finish(first, Err("late".into())), None);
        assert!(matches!(queue.items[0].phase, Phase::Running(_)));
    }

    #[test]
    fn pause_and_mass_cancellation_leave_finished_rows_intact() {
        let mut q = Queue {
            paused: true,
            ..Queue::default()
        };
        q.add(vec![sample(), sample(), sample()], None).unwrap();
        assert!(q.start_next().is_none());
        q.paused = false;
        let (id, _, _) = q.start_next().unwrap();
        q.finish(id, Err("test".into()));
        let (_, _, token) = q.start_next().unwrap();
        q.cancel_all();
        assert!(token.stopped());
        assert!(q.start_next().is_none());
        assert_eq!(q.items.len(), 1);
        assert!(matches!(q.items[0].phase, Phase::Failed(_)));
        q.clear();
        assert!(q.items.is_empty());
    }

    #[test]
    fn capacity_failure_never_partially_adds_a_batch() {
        let mut q = Queue::default();
        q.add(vec![sample()], None).unwrap();
        assert!(
            q.add((0..clipboard::LIMIT).map(|_| sample()).collect(), None)
                .is_err()
        );
        assert_eq!(q.items.len(), 1);
    }

    #[test]
    fn splitting_manual_paste_holds_excluded_items_and_prevents_partial_copyback() {
        let mut q = Queue::default();
        q.automatic(false);
        q.add(vec![sample(), sample(), sample()], Some(72)).unwrap();
        q.items[1].selected = false;
        assert_eq!(q.held(), 2);
        q.release_batch();
        assert!(q.items.iter().all(|r| r.revision.is_none()));
        assert_ne!(q.items[0].batch, q.items[1].batch);
        let (id, _, _) = q.start_next().unwrap();
        assert_eq!(id, 1);
        q.remove(id);
        let (last, _, _) = q.start_next().unwrap();
        assert_eq!(last, 3);
        q.remove(last);
        assert!(q.start_next().is_none());
        q.items[0].selected = true;
        assert_eq!(q.held(), 1);
    }

    #[test]
    fn new_copies_wait_for_the_next_manual_batch() {
        let mut q = Queue::default();
        q.automatic(false);
        q.add(vec![sample()], None).unwrap();
        assert_eq!(q.held(), 1);
        q.release_batch();
        let (first, _, _) = q.start_next().unwrap();
        q.add(vec![sample()], None).unwrap();
        q.remove(first);
        assert_eq!(q.held(), 1);
        assert!(q.start_next().is_none());
        q.automatic(true);
        assert!(q.start_next().is_some());
    }
}
