# Android Compatibility

OpenRecover currently supports ADB enumeration on any Android version for which
the installed ADB can establish an authorized connection. It reads standard
build properties only after state is `device`. `unauthorized` and `offline` are
reported without pretending logical access exists. Raw internal access and SD
card access default to false; root is true only when `adb shell id -u` returns
exactly `0`. Manufacturer support is therefore capability-based, not a brand or
version promise. No real device was tested in this milestone because ADB is not
installed and no authorized test device was supplied.

