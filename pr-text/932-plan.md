# Plan for #932: write a scan of several devices and several clouds

Based on `main` at `54e2907924`. Only `scx-step`.

**Today.** The reader takes a `SCAN_3D_MODEL` with any number of `SCANNER_BASIC_PROPERTIES` and clouds (`ImportedMesh::scanners`, one `points` entry per cloud). `write::Scan` holds one dataset and one optional `scanner`, and `write/scan.rs` `model` writes one device and one dataset. A scan read with more cannot be written back.

**Change**

1. `write::Scan` keeps its own cloud as it is and gets two lists: `more_scanners: Vec<Scanner>`, the further devices, and `more_clouds: Vec<Cloud>`, the further clouds. `write::Cloud` (new) has a name, points and the three optional channels, as a `Scan` has. Both lists are empty by default, so callers today and the files they write do not change.
2. `model` writes one `SCAN_3D_MODEL` with all devices and all datasets, in the order given. Without a device, or with one device and one cloud, the file is as before, byte for byte.
3. Several clouds without a device cannot be one `SCAN_3D_MODEL`, since the schema wants at least one entry in both sets. They are refused by name, not split into several scans.
4. `check` goes through every cloud and every device. Both limits, the reader's on points and the caller's on entries, count all clouds of a scan together. A fault in a further cloud or device names it by its index.
5. Splitting into several files copies all of it (`Scan::for_file`), with a look at the stop in each block of samples of each cloud.
6. The README's note that such a scan cannot be written back goes, and the section on writing a scan says how.

**Tests** (`tests/write/scans.rs`)

- A file with one `SCAN_3D_MODEL` of the devices 7 and 8 and two clouds is read, written and read again: the same two devices, the same two clouds with their channels, one scan. In editions 2 to 4, and from split files.
- Limits: the entries of all clouds against a limit exactly met, and short by one.
- Refusals: an empty further cloud, a channel of the wrong length, a bad value and a bad uncertainty in a further cloud or device, and several clouds without a device.
- A stop is heard in the second cloud.
- A scan of one device and one cloud writes the same text as on `main`.
