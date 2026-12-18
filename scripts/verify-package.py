"""Check the Android feature boundary before packaging an NSH app."""

from pathlib import Path
from zipfile import ZipFile
import tomllib

root = Path(__file__).resolve().parent.parent
package = tomllib.loads((root / "Cargo.toml").read_text())
assert package["package"]["name"] == "nsh-aincrad"
feature = "android-background-monitor"
assert feature in package["features"]["default"]
assert feature in package["features"]

metadata = package["package"]["metadata"]["nsh"]
base = metadata["android"]
monitor = metadata["features"][feature]["android"]
assert base["libraries"] == ["android/aincrad-core.jar"]
assert monitor["libraries"] == ["android/aincrad-background-monitor.jar"]
assert not base.get("permissions")
assert any("MediaDetectionService" in item for item in base["application"])
assert all("MediaMonitorService" not in item for item in base["application"])
assert any("MediaMonitorService" in item for item in monitor["application"])
assert set(monitor["permissions"]) == {
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_SPECIAL_USE",
    "android.permission.POST_NOTIFICATIONS",
}

with ZipFile(root / base["libraries"][0]) as jar:
    classes = {entry for entry in jar.namelist() if entry.endswith(".class")}
    assert classes == {
        "com/asuna/mediadetection/MediaDetectionService.class",
        "com/asuna/mediadetection/MediaSessions.class",
    }, classes

with ZipFile(root / monitor["libraries"][0]) as jar:
    classes = {entry for entry in jar.namelist() if entry.endswith(".class")}
    assert classes == {
        "com/asuna/mediadetection/MediaMonitorService.class",
        "com/asuna/mediadetection/MediaMonitorService$1.class",
        "com/asuna/mediadetection/MediaMonitorEvents.class",
    }, classes

print("Android snapshot-only and foreground-monitor feature boundaries verified.")
