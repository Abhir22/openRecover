# Android Device Compatibility

| Scenario | Test category | Status |
|---|---|---|
| Authorized ADB device | Mocked | Passed |
| Unauthorized device | Mocked | Passed |
| Offline/disconnected state | Mocked | Passed for offline parsing; live disconnect pending |
| Multiple devices | Mocked | Passed enumeration; acquire requires explicit serial unless exactly one is authorized |
| Manufacturer/model/codename/API | Mocked | Passed property normalization |
| ABI, USB state, shared storage | Mocked | Passed |
| Samsung/Xiaomi/Pixel/other real hardware | Real device | Not tested |

Compatibility is capability-based. No manufacturer or Android-version range is
claimed from mocked tests. Install Android SDK Platform-Tools and authorize a test
device before real validation.

