# Live Action

OpenDeck plugin with two keypad actions. Each one can run shell commands, and a separate command keeps the key title current.

The actions are listed in the **Custom** category. Installing [Steam Recent](https://github.com/RomBouvet/opendeck-steam-recent-games) as well puts both plugins in that same category.

## Install

Linux, x86_64. [OpenDeck](https://github.com/nekename/OpenDeck) and a Rust toolchain (`rustup`, or `cargo` already on `PATH`).

```sh
git clone https://github.com/RomBouvet/opendeck-dynamic-labels.git
cd opendeck-dynamic-labels
./build.sh
```

Copy the built plugin into OpenDeck's user plugin directory:

```sh
cp -a me.rb.liveaction.sdPlugin ~/.config/opendeck/plugins/
```

A symlink works too. If the link points outside `~/.config/opendeck`, turn on **Settings → Developer mode** in OpenDeck. That mode is required for this layout; OpenDeck refuses it otherwise.

```sh
ln -sfn "$PWD/me.rb.liveaction.sdPlugin" ~/.config/opendeck/plugins/me.rb.liveaction.sdPlugin
```

Restart OpenDeck. **Run Command** and **Toggle** appear under **Custom**.

`icons/plugin.png` is the category icon shipped with the repository. Replacing that file locally changes only your OpenDeck install.

## Run Command

- **Key down** and **Key up** run when the key is pressed and released. The first line they print becomes the key text immediately.
- **Title** is a second command, used only by the refresh, so the periodic read does not repeat the press command.
- **Refresh** is the period in seconds (1 to 3600).

## Toggle

- **State 0** and **State 1** are the two commands. A release runs one of them, and the first line it prints becomes the key text.
- **Title** is the refresh script. It is not run on the press.
- **State check** is optional. When it prints `0` or `1` (also `off`/`on`, `false`/`true`, `no`/`yes`), that value is the visible state on the refresh. Leave it empty and the plugin remembers the last press.

A failing command flashes the key alert. A failing title command shows `!`.

The title command is whatever prints the text you want. One machine might read a mouse with Solaar, another with ratbagctl. The plugin does not know which.

Commands run one at a time through `sh -c`, so a device tool is not called twice at once.

## License

MIT
