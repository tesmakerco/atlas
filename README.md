# Atlas

A map of your machines, projects and services that draws itself. It looks, guesses, shows its proof, and asks you only what it is unsure of.

![Atlas: click an online service, see which projects use it, and open the line of code that proves it](docs/atlas.gif)

## Try it

You need Linux on an ordinary 64-bit PC (x86_64) and a browser. It is one program that needs nothing else.

    curl -LO https://github.com/tesmakerco/atlas/releases/latest/download/atlas-linux-x86_64.tar.gz
    tar xzf atlas-linux-x86_64.tar.gz
    ./atlas-linux-x86_64/atlas open

If you had the Python version, [move its data first](#if-you-had-the-python-version).

Your browser opens with a list of what the map may look at. Tick what you want and press the button. Ctrl+C in the terminal stops it. To remove Atlas, delete the folder and the download, and `~/.local/share/atlas`, where it keeps what it found.

Below, `atlas` means that program. Put it somewhere on your path to type it like that, for example `cp atlas-linux-x86_64/atlas ~/.local/bin/`.

It can look at your other machines too, once you say yes to them. They need nothing installed.

To check the download, get `SHA256SUMS` from the [same page](https://github.com/tesmakerco/atlas/releases/latest), put it beside the file and run `sha256sum -c SHA256SUMS`.

It looks for projects in your home folder and `/srv`. For anywhere else, run `atlas answer folders /path/one,/path/two`.

These make the map fuller when you have them, and it works without them: git, Docker or Podman, Tailscale, `avahi-browse` (TVs, speakers and printers), and SSH keys for your other machines.

It has been used on Linux only. On a Mac some parts, such as open ports and background jobs, will be missing. Windows is not supported.

## Build it yourself

For another kind of computer, or to change it, you need [Rust](https://rustup.rs) 1.95 or newer and a C compiler.

    git clone https://github.com/tesmakerco/atlas
    cd atlas
    cargo build --release
    ./target/release/atlas open

To look at your other machines too, build it with `./build.sh` instead. That needs two more targets, once: `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`. It puts a small helper for each kind of computer inside the program.

## If you had the Python version

Atlas used to be Python. It is now one program, and everything it kept still works. Stop the old one, then in its folder:

    mkdir -p ~/.local/share && mv -T data ~/.local/share/atlas

If that says the folder is not empty, the new Atlas has already run and made its own. Rename that one, then run the line again.

Then get the download, or `git pull` and build it.

- **Move `data` before the first look.** It holds your answers, labels, keys and the folders you closed. If you forget, the download starts from nothing and looks in the folders you had closed. Only a program built in that folder uses the `data` in it, and only until `~/.local/share/atlas` exists.
- Your own logos move from `page/logos` to `~/.local/share/atlas/logos`.
- `python3 atlas.py` becomes `atlas`, with the same words after it. An agent that used `atlas.py mcp` needs the new lines under [Agents](#agents).
- Your other machines no longer need Python.
- To stay on the last Python version: `git checkout 13d661e`.

## Setting it up with an AI agent

Give your agent the address of this page and say "set this up for me". These are its steps.

1. Check for Linux on x86_64 (`uname -sm`). If an older, Python Atlas is there, move its data first (see above). Nothing needs root.
2. Get the download and check it, as under [Try it](#try-it). The program is `atlas-linux-x86_64/atlas`. On another kind of computer, [build it](#build-it-yourself). If Rust is missing, ask the person before you install it.
3. Take the first look: `atlas scan`. It reads this machine only, contacts nothing else, and can take a minute.
4. Show the person the choices: `atlas access`. Everything beyond this machine (Tailscale, devices that announce themselves, other machines, the home network and logos from the internet) is off until the person says yes. Ask them which ones they want, then run `atlas access allow <id>` for those only. Do not use `allow all` unless they ask for it.
5. Start the map and leave it running in the background: `atlas open --quiet`. It is at http://localhost:8799, on this machine only. For another port, put the number after `open`.
6. Check that it answers: `curl http://localhost:8799/look/home`. Then give the person the address.
7. Go through `atlas questions`. Answer what their files prove, with `atlas answer <id> <value>`, and ask them about the rest.

To use the map as tools afterwards, see [Agents](#agents). That changes the agent's own settings, so ask first. Everything it learns is in its data folder, `~/.local/share/atlas`, which is private: never commit it or send it anywhere.

## What it does

- **Finds** projects by their own marks (a git folder, a package file, a compose file), in whatever folders you use. It skips system files, tools and caches. It also skips backups and old copies: a project without git whose name, or a folder it is in, looks like one (`shop-old`, `backups`, `archive`), and such folders inside a project without git. A project with its own git folder is still read, with everything in it, also inside `backups`. To include one that was skipped, name it: `atlas answer folders ~/backups`. A script that a background job runs is read wherever it is, unless you closed the folder or its name looks private.
- **Finds what runs**: Docker compose services, background jobs you added, open ports, and devices that announce themselves at home.
- **Draws lines** from what the code really says: addresses, ports, container names and folders. Each line keeps the file and line number that proves it. A dashed line is a guess.
- **Colors by purpose**: films, the house, AI, network, files, games, desktop. The first screen has the key, and clicking a color shows only those. Inside a project, color is the language of each file. Bigger means more code, or more things joined to it.
- **Logos**: the icon in a project's own files (a web page icon, or an Android app's), the program's web page on your machine, any you put in `logos` in the data folder, and the apps on this computer. If you tick "Logos from the internet", also a [public collection for home servers](https://github.com/homarr-labs/dashboard-icons) and the front page of online services your code mentions. The collection's list is searched here, so your project, machine and account names are never sent. Those sites do see your internet address and which logos are fetched. They are kept in `logos.json` in the data folder and looked at again when they change. An icon you picked always wins.
- **Shows what is off**: failed, switched off, not changed for a month, and the same name in two places. It lists them and removes nothing.
- **Opens code**: click a file and its text appears beside the map. A line of proof opens the file at that line.
- **Asks** a few questions, each with its guess already in use. Skip them all and the map still works.

## Your own labels and icons

Click anything, then "Edit label and icon": a label, a sentence on what it is, a color, and any icon or logo. It works for things, folders and files. The real name stays below your label, search finds both, and "Put it back as it was" undoes it.

    atlas label my-app:src/ "The new app" --icon tv --what "The one that is in use"
    atlas label my-app:src/ --clear
    atlas labels

Agents have the same as the `label` tool. Labels are kept in `labels.json` in the data folder.

## Access

The first look reads this machine only. To close any folder, run `atlas answer closed:~/folder closed`: what was read from it is dropped, and it is not opened again. That works for any folder: a project, one inside it, one above several, your whole home folder (`closed:~`), `/srv` or one you added. It closes the same folder on every machine. For a machine that is asleep, what it showed from there is dropped right away; write the folder the way the map shows it, since a link on that machine cannot be followed then. The first screen then lists every other way in you already have. All of them are off until you tick them. "Allow all" ticks everything.

- **Tailscale**: the names of your own machines and phones, from the Tailscale program on this machine.
- **Devices that announce themselves**: asks the home network which TVs, speakers and printers are there, with `avahi-browse`.
- **Logos from the internet**: see Logos above.
- **Your SSH list**: the names of machines you sign in to. Never the keys.
- **Your home network**: knocks on 24 well-known doors of each address. Private networks only, up to 1,024 addresses each. Add other networks by hand.
- **Each machine**: projects, Docker, jobs and open ports, read with the SSH sign-in you already have.
- **Any machine found later**: looks inside when your key already opens it. A machine you never signed in to is left alone.

When something is blocked, the list says why and gives the command that fixes it. It never asks for a password and never uses root.
In a terminal: `atlas access`, `atlas access allow all`. An agent can read the list but its tools cannot say yes.

### Large setups

With nine or more machines the first screen groups them by network, or by the first part of their names when they share one network. One of the questions changes that or turns it off. TVs, phones, cameras and similar devices are grouped too once there are many. `atlas access allow machines` (or `networks`) says yes to all of them at once.

### Lights, plugs and other devices

When Home Assistant's own folder can be read, on this machine or one you allowed, each light, plug, lock, blind, camera and the like shows by name and room, with no key. It reads three lists (areas, devices and entities) and keeps only name, kind, maker, model and room. Phones, people, watches and sensors are left out.

### Home Assistant

Sign in from the Access screen, or with `atlas key homeassistant <address>`, which asks for the key without showing it. `--forget` removes it.

- Make the key as a user who is not an administrator. Home Assistant has no read-only keys, so the key itself could switch things. This program only ever reads two lists with it: `/api/components` and `/api/states`.
- Kept: what it is joined to, how many lights, sensors, automations and so on, and which TVs already on the map it controls. The second list also holds names, people and places. Those are read, dropped at once and never saved.
- The key is in `homeassistant.key` in the data folder, readable only by your login. It is not encrypted. It is sent only to a home address, never follows a redirect, and is never shown on the page or to an agent through the MCP tools.
- With a plain `http` address the key crosses your home network unencrypted, as with any app that uses one.
- A refused key is not tried again until you enter a new one.

### Proxmox

Sign in from the Access screen, or with `atlas key proxmox <address>`. Add one key for each cluster or separate server.

- The screen gives three commands that make a user with the `PVEAuditor` role, which can only look. The key's rights are checked first, and a key that could change anything is turned down.
- The fingerprint of Proxmox's certificate is shown for you to compare before the key is sent, also when this machine already trusts the certificate. If the certificate changes later, the key is not sent and you are asked to sign in again.
- Read: `/access/permissions` and `/cluster/resources`. Kept: the names, numbers, server and on or off state of servers, virtual machines and containers. Templates, storage, tags and pools are left out.
- A virtual machine that was already on the map moves inside its server when the names match.

## Agents

**From only the link.** Give any agent the address of the page, with or without the part after `#`. It gets a short guide in place of the page, and reads the map as text: `look/<id>`, `find?q=`, `affects/<id>`, `read/<id>:<file>`, `off`, `access` and `questions`. The same seven are tools at `/mcp` (streamable HTTP, no sign-in). None of them can change anything. An agent in a browser finds the guide under "For AI agents".

**On this machine**, with changes:

The same questions and answers work from the command line (`atlas` alone lists the commands) and as MCP tools:

    {"mcpServers": {"atlas": {"command": "/path/to/atlas", "args": ["mcp"]}}}

An agent can answer, name and describe things, and add lines. It cannot open a closed folder or a new machine: that takes the person.

## What it never does

- It changes nothing on any machine it looks at, and never sends your map anywhere. It asks the internet for one thing, logos, and only after you tick that.
- It visits another machine only after you say yes, with the SSH key you already use.
- It never opens files that usually hold secrets, or folders whose names look private or that you closed, also when they are inside another project or a link leads there. It does see the names of what is in them.
- It keeps file names, sizes, names of functions, and the addresses code mentions. Of the text in your files it keeps only one short sentence on what a project is, comments from compose files, descriptions of jobs, and a project's icon. No other contents are kept. A file you click is read at that moment, shown, and not saved. Anything in it that looks like a password or key is covered first, though an unusual one could slip through.
- The page answers only on this machine. Anyone else with a login on this machine could open it too, so do not run it on a computer you share with people you would not show the map.

Everything it keeps is in `~/.local/share/atlas`. Delete that folder to start again. To keep it somewhere else, name the folder in `ATLAS_DATA`, or make a folder called `data` beside the program.

On another machine it puts its helper in a temporary folder of its own, runs it, and removes it again.

## Parts

| File | Job |
| --- | --- |
| `look/src/probe.rs` | Looks at one machine. It also runs on the machines you allowed, and it only reads |
| `look/src/peek.rs` | Reads one file you clicked, on the machine it is on, and covers passwords and keys |
| `look/src/icon.rs`, `web.rs`, `util.rs` | Icons, web addresses, and small things the others share |
| `atlas/src/core.rs` | The scan, your answers, and how another machine is visited |
| `atlas/src/around.rs` | Lists your Tailscale machines and devices on the home network |
| `atlas/src/access.rs` | Lists the ways in, and scans the home network when allowed |
| `atlas/src/signin.rs` | Signs in to Home Assistant and Proxmox, and keeps the keys |
| `atlas/src/brain.rs` | Turns findings into things, lines and questions |
| `atlas/src/read.rs` | The map as text, for the terminal and for agents |
| `atlas/src/logos.rs` | Finds logos and keeps them fresh |
| `atlas/src/labels.rs` | Keeps your own labels and icons |
| `atlas/src/serve.rs`, `http.rs`, `net.rs` | The local page, the agent tools, and the connections they use |
| `atlas/src/main.rs` | Commands |
| `atlas/known.json` | What common services and websites are |
| `atlas/page/` | The map |
| `look/tests/`, `atlas/tests/` | Check that the promises above are kept |

## Make it better

Ideas, fixes and forks are welcome. It is Rust, and plain JavaScript for the page, which is built into the program: change a file, build, and run it again. Two easy places to start:

- `atlas/known.json` says what common services and websites are. Add the ones you run.
- `look/src/probe.rs` finds things. It and `peek.rs` beside it are the parts that run on other machines, and they must only ever read.

Run the tests before you send a change: `./build.sh` once, so that the helpers are there to test, then `cargo test --release`. They stay off the internet once the packages are there.

When you report a problem, please leave out the data folder: it holds your own map. Pictures of your map show the names of your machines and projects too.

Atlas is not connected to the makers of the programs it shows. Their names and logos belong to them.

## License

MIT. See [LICENSE](LICENSE).
