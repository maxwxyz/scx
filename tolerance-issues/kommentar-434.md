**Results: which part was measured, and when**

This came up while checking which inputs a tolerance study can take from QIF. The results read in [472](https://github.com/tangency-labs/scx/pull/472) (at `15e532bd`) give value, limits, status, uncertainty and the requirement of each measurement. That is enough for the mean and the spread of one characteristic. Two things a study needs are in QIF 3.0 and are not kept:

| Needed | Why | Where QIF 3.0 has it |
|---|---|---|
| The part that was measured | Two characteristics can only be paired when both values come from the same part. Without it no correlation can be computed | [`ActualComponentId`](https://qualityinformationframework.github.io/qif3-browser/Characteristics_xsd_Complex_Type_CharacteristicMeasurementBaseType.html) on a measurement, [`ActualComponentIds`](https://qualityinformationframework.github.io/qif3-browser/QIFResults_xsd_Complex_Type_MeasurementResultsType.html) on a set |
| Its serial number | The same part in two files | [`SerialNumber`](https://qualityinformationframework.github.io/qif3-browser/QIFResults_xsd_Complex_Type_ActualComponentType.html) of the actual component |
| Its place in the assembly | Two occurrences of one part are two inputs of a study | `AsmPathId` of the actual component |
| The time | Order of the values, to tell a drift from scatter | `TimeStamp` on a measurement, `InspectionStart` in the set's `InspectionTraceability` |

All of them are optional in the schema, so each is an `Option` and stays empty when the file does not say.

Proposed fields:

- `Measurement`: `component: Option<u32>` and `time`
- `ResultSet`: `components: Vec<u32>` and `started`
- `Results`: `components`, a list with id, serial number and assembly path

When a measurement names no component and its set names exactly one, the reader leaves the measurement's field empty. The caller can see both and decides.

Checks:

- [ ] Two parts with serial numbers `001` and `002`, two characteristics each: four measurements, paired by component as (10.01, 20.02) and (10.03, 20.05).
- [ ] The same file without `ActualComponentId`: four measurements, no component on any of them, and nothing is guessed from their order.
- [ ] An id that names no actual component is listed as skipped, and its value is kept.
- [ ] A time with an offset and a time without one stay apart.
