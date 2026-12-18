# nsh-aincrad

An NSH native module for reading media sessions, with optional Android
foreground monitoring and a TypeScript polling helper.

## Use in a Native Shell project

Add this directory to an NSH project with `nsh add --path ../nsh-aincrad`
(or add the repository with `nsh add github:OWNER/nsh-aincrad`). Import the
module from `nsh-aincrad`:

```ts
import {
  getMediaSessions,
  monitorMediaSessions,
  hasNotificationAccess,
  openNotificationSettings,
  startBackgroundMonitor,
  stopBackgroundMonitor,
} from "nsh-aincrad";

const sessions = await getMediaSessions();
const stopPolling = monitorMediaSessions({
  onStart: (session) => console.log("playing", session),
  onEnd: (session) => console.log("ended", session),
  onError: (error) => console.error(error),
});
// Later: stopPolling();
```

On Android, the user must enable notification-listener access before snapshots
or foreground monitoring can read other apps' media sessions:

```ts
if (!(await hasNotificationAccess())) await openNotificationSettings();
// After the user grants access and returns:
await startBackgroundMonitor(1000);
// Later: await stopBackgroundMonitor();
```

`monitorMediaSessions()` is a TypeScript polling helper while the app is
running; it does **not** start the Android foreground service. The native
foreground service starts only when `startBackgroundMonitor()` is called.
Use `getBackgroundMonitorStatus()` and `drainBackgroundMonitorEvents()` to
inspect its state and retrieve events. Android foreground-service
restrictions still apply.

## Android feature

`android-background-monitor` is **enabled by default**. It adds
`MediaMonitorService`, its JAR, and its foreground-service permissions and
manifest entry to packaged Android apps. The snapshot-only build retains
`MediaDetectionService`, which is the notification listener needed to access
media sessions; no foreground monitor is packaged.

To exclude the background monitor from a Rust NSH app, ensure **every**
Cargo dependency on this crate disables defaults:

```toml
[dependencies]
nsh-aincrad = { path = "../nsh-aincrad", default-features = false }
```

Cargo features are additive: any dependency that enables the default feature
turns the monitor back on. Check the resolved app dependency graph before
packaging. If your NSH setup automatically creates a separate dependency
with default features enabled, turn those defaults off there as well. NSH's
`nsh add` dependency entry exposes extra features, not a documented
`default-features` switch for TSX-only apps. In a snapshot-only build, calling
the background-monitor APIs returns an explicit feature-disabled error.

Android packaging requirements are declared in `Cargo.toml` under
`package.metadata.nsh.android` and
`package.metadata.nsh.features.android-background-monitor.android`.
Do not manually include both JARs in an app's `nsh.json`: NSH adds the
appropriate JARs from Cargo metadata.

## Build and verify

The checked-in JARs are required when the library is linked into an Android
project. To rebuild them, install the Android SDK platform 35 and JDK, then run:

```sh
bash scripts/build-android-jars.sh
cargo test
cargo test --no-default-features
node --test tsx/index.test.mjs  # Node 24+
```

Set `ANDROID_HOME` or `ANDROID_SDK_ROOT`, or point `ANDROID_JAR` directly at
an `android.jar`. `aincrad-core.jar` contains the snapshot implementation;
`aincrad-background-monitor.jar` contains only the foreground service.
The GitHub Actions CI runs Rust tests on Linux, Windows and macOS, checks
both Android feature configurations, and recompiles the JARs. The separate
build workflow creates a downloadable NSH source bundle on a version tag
or manual dispatch. The bundle is not a platform-specific binary: NSH compiles
the Rust crate inside the consuming app.
