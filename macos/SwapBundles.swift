// Used only by update.sh after both copies pass signing and notarization checks.
import AppKit
import Darwin

func refuse(_ reason: String) -> Never {
    FileHandle.standardError.write(Data((reason + "\n").utf8))
    exit(1)
}

let args = CommandLine.arguments
guard args.count == 4 else { refuse("Use macos/update.sh.") }
let installed = args[1]
let staged = args[2]
var a = stat()
var b = stat()
guard lstat(installed, &a) == 0, lstat(staged, &b) == 0,
      a.st_mode & S_IFMT == S_IFDIR, b.st_mode & S_IFMT == S_IFDIR,
      a.st_dev == b.st_dev, a.st_ino != b.st_ino,
      "\(a.st_dev):\(a.st_ino)" == args[3]
else { refuse("The installation changed or isn't on the staging volume.") }
guard NSRunningApplication.runningApplications(withBundleIdentifier: "app.bloodyclipper").isEmpty
else { refuse("Quit BloodyClipper and let all jobs finish first.") }
guard renamex_np(installed, staged, UInt32(RENAME_SWAP)) == 0 else {
    refuse("The filesystem refused atomic replacement. The installed app is unchanged.")
}
