# Battery engine

Reported health equals full-charge capacity divided by design capacity, multiplied by 100. Values above 100% are preserved. Firmware estimates can change with calibration and manufacturing variation.

The runtime estimator uses remaining energy and valid discharge-rate samples from the last five minutes. At least three samples are required. It favors samples with similar CPU and available GPU activity and clears the window when the Windows power plan changes. It displays a short estimate, a mean-rate estimate and a range based on recent rate percentiles. The estimate is unavailable while charging or when absolute energy is missing.

Charging sessions start and end when charging transitions are observed. An interrupted session is marked partial. Plug-in events do not establish a lifetime cycle count. Multiple system batteries are queried independently. Aggregate rates and capacities require compatible readings from every detected battery.

A charging threshold is a reminder. PowerWatch does not control the charger.
