# Power

The Power page uses UPower's root and DisplayDevice properties. Unknown state is not converted to a guessed percentage. TimeToFull or TimeToEmpty is shown only for the matching state and a positive estimate. Sleep, reboot and power-off require a separate user confirmation and use logind's interactive calls with existing system authorization. No private compositor commands, setuid helpers, lid switching policy or new inhibition mechanism are installed. Inhibitor lifetime management and a shell battery indicator remain future work.
