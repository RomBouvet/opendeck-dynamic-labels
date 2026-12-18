# Live Action

OpenDeck plugin with two keypad actions. Each one can run shell commands, and a separate command keeps the key title current.

Commands run one at a time through `sh -c`, so a device tool is not called twice at once.

## Run Command

- **Key down** and **Key up** run when the key is pressed and released.
- **Title** is a command. Its first line of stdout becomes the key text.
- **Refresh** is the period in seconds (1 to 3600). The title also refreshes after a press.

## Toggle

- **State 0** and **State 1** are the two commands. A release runs the command of the other state.
- **Title** works the same way as on Run Command.
- **State check** is optional. When it prints `0` or `1` (also `off`/`on`, `false`/`true`, `no`/`yes`), that value is the visible state. Leave it empty and the plugin remembers the last press.

A failing command flashes the key alert. A failing title command shows `!`.

The title command is whatever prints the text you want. One machine might read a mouse with Solaar, another with ratbagctl. The plugin does not know which.

## Build

```sh
./build.sh
```

The OpenDeck plugin directory is `me.rb.liveaction.sdPlugin`. Link that folder into `~/.config/opendeck/plugins/` and restart OpenDeck.
