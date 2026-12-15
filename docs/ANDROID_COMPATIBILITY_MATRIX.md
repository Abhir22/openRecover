# Android Compatibility Matrix

No physical Android device or OS version has been tested. “Mocked pass” verifies
parsing/control flow only, not manufacturer or platform compatibility.

| Capability / scenario | Evidence | Status |
|---|---|---|
| Authorized ADB state | Mock runner | MOCKED PASS |
| Unauthorized state | Mock runner | MOCKED PASS |
| Offline state | Mock runner | MOCKED PASS |
| Multiple device enumeration | Mock runner | MOCKED PASS |
| Manufacturer, model, codename, API, fingerprint | Mock properties | MOCKED PASS |
| ABI list, USB state, shared volumes | Mock properties/df | MOCKED PASS |
| Logical shared-media copy and hashes | Mock files | MOCKED PASS |
| Device disconnect/interrupted pull | No dedicated test | NOT TESTED |
| Android 8–16, Samsung, Xiaomi, Pixel, other hardware | No devices | NOT TESTED |
| External SD card on a phone | No device/media | NOT TESTED |
| AndroidQF execution | No Go/binary adapter | BLOCKED |
| App-private/raw/physical acquisition | Intentionally unsupported | NOT IMPLEMENTED |
