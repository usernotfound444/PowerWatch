# Power measurements

Watts describe power. Watt-hours describe energy. Battery class rates are converted from mW to W only when absolute units are available. Positive rates indicate charging and negative rates indicate discharge.

NVML power is a GPU reading. CPU package and wall-socket power are unavailable. PowerWatch never adds component readings to claim exact system consumption.

Observed discharge energy uses trapezoidal integration between consecutive valid samples. Intervals longer than three sampling periods or 60 seconds, whichever is greater, are excluded. The session total covers only observed discharge intervals and resets when the application restarts.

The cost calculator uses user-entered watts, hours and price per kWh. Monthly estimates use 30 days and annual estimates use 365 days. Actual billing depends on the meter and tariff.
