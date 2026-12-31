"""Compare published files. Keep all inputs and outputs under a fresh scratch path."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import subprocess
import PIL
from PIL import Image, ImageChops, ImageStat

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)

def inspect(src, dest):
    with Image.open(src) as source, Image.open(dest) as result:
        if result.format != 'WEBP' or result.size != source.size or result.n_frames != 1:
            raise ValueError(f'Format, dimensions or frame count changed: {dest}')
        if any(key in result.info for key in ['exif', 'icc_profile', 'xmp']):
            raise ValueError(f'Unexpected metadata: {dest}')
        delta = ImageChops.difference(source.convert('RGB'), result.convert('RGB'))
        mse = sum(ImageStat.Stat(delta).sum2) / (3 * source.width * source.height)
        return dict(bytes=dest.stat().st_size, sha256=digest(dest),
                    rgb_psnr_db=round(10*math.log10(255**2/mse), 3) if mse else 'exact')

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('fixtures', type=Path)
    parser.add_argument('work', type=Path)
    parser.add_argument('--isolated', type=Path)
    parser.add_argument('--prepare-only', action='store_true')
    parser.add_argument('--app', type=Path, default=Path('target/RustyClipper.app/Contents/MacOS/rustyclipper'))
    args = parser.parse_args()
    args.work.mkdir()
    src = args.work/'inputs'
    src.mkdir()
    records = []
    for name in ['photo.jpg', 'graphic.png', 'bigphoto.jpg']:
        original = args.fixtures/name
        path = src/(original.stem+'.png')
        with Image.open(original) as image:
            rgb = image.convert('RGB')
            rgb.info.clear()
            rgb.save(path)
        records.append(dict(name=path.name, original_sha256=digest(original),
                            input_sha256=digest(path), dimensions=rgb.size, input_bytes=path.stat().st_size))
    if args.prepare_only:
        return
    app = args.work/'native'
    app.mkdir()
    run(args.app, 'compress', '--format', 'webp', '--quality', 'high', '--no-resize', '--strip',
        '--out', app, '--json', *sorted(src.glob('*.png')))
    for record in records:
        path = src/record['name']
        if digest(path) != record['input_sha256']:
            raise ValueError('Input changed')
        rc = app/(path.stem+'.small.webp')
        control = args.work/(path.stem+'.control.webp')
        run('cwebp', '-q', '90', '-m', '4', '-metadata', 'none', '-quiet', path, '-o', control)
        results = {'rustyclipper': inspect(path,rc), 'cwebp': inspect(path,control)}
        if args.isolated:
            output = args.work/(path.stem+'.isolated.webp')
            run(args.isolated, path, output, '90')
            results['compresso_encoder'] = inspect(path, output)
        record.update(results=results, identical=len({v['sha256'] for v in results.values()}) == 1)
    print(json.dumps(dict(pillow=PIL.__version__, cwebp=subprocess.check_output(
        ['cwebp','-version'],text=True).splitlines()[0], quality=90, files=records),indent=2))

if __name__ == '__main__':
    main()
