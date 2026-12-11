# Power

The Power page uses UPower's root and DisplayDevice properties. Unknown state is not converted to a guessed percentage. TimeToFull or TimeToEmpty is shown only for the matching state and a positive estimate. Sleep, reboot and power-off require a separate user confirmation and use logind's interactive calls with existing system authorization. No private compositor commands, setuid helpers, lid switching policy or new inhibition mechanism are installed. Inhibitor lifetime management and a shell battery indicator remain future work.

An optional Settings checkbox requests a logind **idle** inhibitor and holds only its returned fd while Settings is alive; uncheck it, close Settings or lose the provider to release the fd. It does not block explicit suspend, reboot or lid events. No inhibitor is acquired automatically. The optional shell status reader shows only available battery/charging, network and output volume state, with a compact Settings shortcut on narrow panels.
