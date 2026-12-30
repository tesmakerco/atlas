# Atlas

A map of your machines, projects and services that draws itself. It looks, guesses, shows its proof, and asks you only what it is unsure of.

![Atlas: click an online service, see which projects use it, and open the line of code that proves it](docs/atlas.gif)

## Try it

You need Linux, Python 3.11 or newer, and a browser. There is nothing else to install.

    git clone https://github.com/tesmakerco/atlas
    cd atlas
    python3 atlas.py open

Your browser opens with a list of what the map may look at. Tick what you want and press the button. Ctrl+C in the terminal stops it. To remove Atlas, delete the folder.

It looks for projects in your home folder and `/srv`. For anywhere else, run `python3 atlas.py answer folders /path/one,/path/two`.

These make the map fuller when you have them, and it works without them: git, Docker or Podman, Tailscale, `avahi-browse` (TVs, speakers and printers), and SSH keys for your other machines.

It has been used on Linux only. On a Mac some parts, such as open ports and background jobs, will be missing. Windows is not supported.

## Setting it up with an AI agent

Give your agent the address of this page and say "set this up for me". These are its steps.

1. Check for Linux and Python 3.11 or newer: `python3 --version`. There are no packages to install and nothing needs root.
2. Download it where the person keeps their projects: `git clone https://github.com/tesmakerco/atlas && cd atlas`. If GitHub says the page does not exist, it is private: the person has to accept the invitation first, and git has to be signed in as them.
3. Take the first look: `python3 atlas.py scan`. It reads this machine only, contacts nothing else, and can take a minute.
4. Show the person the choices: `python3 atlas.py access`. Everything beyond this machine (Tailscale, devices that announce themselves, other machines, the home network and logos from the internet) is off until the person says yes. Ask them which ones they want, then run `python3 atlas.py access allow <id>` for those only. Do not use `allow all` unless they ask for it.
5. Start the map and leave it running in the background: `python3 atlas.py open --quiet`. It is at http://localhost:8799, on this machine only. For another port, put the number after `open`.
6. Check that it answers: `curl http://localhost:8799/look/home`. Then give the person the address.
7. Go through `python3 atlas.py questions`. Answer what their files prove, with `python3 atlas.py answer <id> <value>`, and ask them about the rest.

To use the map as tools afterwards, see [Agents](#agents). That changes the agent's own settings, so ask first. Everything it learns is in `data/`, which is private and is not part of the repo: never commit it or send it anywhere.

## What it does

- **Finds** projects by their own marks (a git folder, a package file, a compose file), in whatever folders you use. It skips system files, tools, caches, copies and backups.
- **Finds what runs**: Docker compose services, background jobs you added, open ports, and devices that announce themselves at home.
- **Draws lines** from what the code really says: addresses, ports, container names and folders. Each line keeps the file and line number that proves it. A dashed line is a guess.
- **Colors by purpose**: films, the house, AI, network, files, games, desktop. The first screen has the key, and clicking a color shows only those. Inside a project, color is the language of each file. Bigger means more code, or more things joined to it.
- **Logos**: the icon in a project's own files (a web page icon, or an Android app's), the program's web page on your machine, any you put in `page/logos`, and the apps on this computer. If you tick "Logos from the internet", also a [public collection for home servers](https://github.com/homarr-labs/dashboard-icons) and the front page of online services your code mentions. The collection's list is searched here, so your project, machine and account names are never sent. Those sites do see your internet address and which logos are fetched. They are kept in `data/logos.json` and looked at again when they change. An icon you picked always wins.
- **Shows what is off**: failed, switched off, not changed for a month, and the same name in two places. It lists them and removes nothing.
- **Opens code**: click a file and its text appears beside the map. A line of proof opens the file at that line.
- **Asks** a few questions, each with its guess already in use. Skip them all and the map still works.

## Your own labels and icons

Click anything, then "Edit label and icon": a label, a sentence on what it is, a color, and any icon or logo. It works for things, folders and files. The real name stays below your label, search finds both, and "Put it back as it was" undoes it.

    atlas.py label my-app:src/ "The new app" --icon tv --what "The one that is in use"
    atlas.py label my-app:src/ --clear
    atlas.py labels

Agents have the same as the `label` tool. Labels are kept in `data/labels.json`.

## Access

The first look reads this machine only. To close any folder, run `python3 atlas.py answer closed:~/folder closed`: what was read from it is dropped, and it is not opened again. That works for any folder: a project, one inside it, one above several, your whole home folder (`closed:~`), `/srv` or one you added. It closes the same folder on every machine. For a machine that is asleep, what it showed from there is dropped right away; write the folder the way the map shows it, since a link on that machine cannot be followed then. The first screen then lists every other way in you already have. All of them are off until you tick them. "Allow all" ticks everything.

- **Tailscale**: the names of your own machines and phones, from the Tailscale program on this machine.
- **Devices that announce themselves**: asks the home network which TVs, speakers and printers are there, with `avahi-browse`.
- **Logos from the internet**: see Logos above.
- **Your SSH list**: the names of machines you sign in to. Never the keys.
- **Your home network**: knocks on 24 well-known doors of each address. Private networks only, up to 1,024 addresses each. Add other networks by hand.
- **Each machine**: projects, Docker, jobs and open ports, read with the SSH sign-in you already have.
- **Any machine found later**: looks inside when your key already opens it. A machine you never signed in to is left alone.

When something is blocked, the list says why and gives the command that fixes it. It never asks for a password and never uses root.
In a terminal: `atlas.py access`, `atlas.py access allow all`. An agent can read the list but its tools cannot say yes.

### Large setups

With nine or more machines the first screen groups them by network, or by the first part of their names when they share one network. One of the questions changes that or turns it off. TVs, phones, cameras and similar devices are grouped too once there are many. `atlas.py access allow machines` (or `networks`) says yes to all of them at once.

### Lights, plugs and other devices

When Home Assistant's own folder can be read, on this machine or one you allowed, each light, plug, lock, blind, camera and the like shows by name and room, with no key. It reads three lists (areas, devices and entities) and keeps only name, kind, maker, model and room. Phones, people, watches and sensors are left out.

### Home Assistant

Sign in from the Access screen, or with `atlas.py key homeassistant <address>`, which asks for the key without showing it. `--forget` removes it.

- Make the key as a user who is not an administrator. Home Assistant has no read-only keys, so the key itself could switch things. This program only ever reads two lists with it: `/api/components` and `/api/states`.
- Kept: what it is joined to, how many lights, sensors, automations and so on, and which TVs already on the map it controls. The second list also holds names, people and places. Those are read, dropped at once and never saved.
- The key is in `data/homeassistant.key`, readable only by your login. It is not encrypted. It is sent only to a home address, never follows a redirect, and is never shown on the page or to an agent through the MCP tools.
- With a plain `http` address the key crosses your home network unencrypted, as with any app that uses one.
- A refused key is not tried again until you enter a new one.

### Proxmox

Sign in from the Access screen, or with `atlas.py key proxmox <address>`. Add one key for each cluster or separate server.

- The screen gives three commands that make a user with the `PVEAuditor` role, which can only look. The key's rights are checked first, and a key that could change anything is turned down.
- Proxmox makes its own certificate, so its fingerprint is shown for you to compare before the key is sent. If the certificate changes later, the key is not sent and you are asked to sign in again.
- Read: `/access/permissions` and `/cluster/resources`. Kept: the names, numbers, server and on or off state of servers, virtual machines and containers. Templates, storage, tags and pools are left out.
- A virtual machine that was already on the map moves inside its server when the names match.

## Agents

**From only the link.** Give any agent the address of the page, with or without the part after `#`. It gets a short guide in place of the page, and reads the map as text: `look/<id>`, `find?q=`, `affects/<id>`, `read/<id>:<file>`, `off`, `access` and `questions`. The same seven are tools at `/mcp` (streamable HTTP, no sign-in). None of them can change anything. An agent in a browser finds the guide under "For AI agents".

**On this machine**, with changes:

The same questions and answers work from the command line (`atlas.py` alone lists the commands) and as MCP tools:

    {"mcpServers": {"atlas": {"command": "python3", "args": ["/path/to/atlas.py", "mcp"]}}}

An agent can answer, name and describe things, and add lines. It cannot open a closed folder or a new machine: that takes the person.

## What it never does

- It changes nothing on any machine it looks at, and never sends your map anywhere. It asks the internet for one thing, logos, and only after you tick that.
- It visits another machine only after you say yes, with the SSH key you already use.
- It never opens files that usually hold secrets, or folders whose names look private or that you closed, also when they are inside another project or a link leads there. It does see the names of what is in them.
- It keeps file names, sizes, names of functions, and the addresses code mentions. Of the text in your files it keeps only one short sentence on what a project is, comments from compose files, descriptions of jobs, and a project's icon. No other contents are kept. A file you click is read at that moment, shown, and not saved. Anything in it that looks like a password or key is covered first, though an unusual one could slip through.
- The page answers only on this machine. Anyone else with a login on this machine could open it too, so do not run it on a computer you share with people you would not show the map.

Everything it keeps is in `data/`. Delete that folder to start again.

## Parts

| File | Job |
| --- | --- |
| `probe.py` | Looks at one machine. It also runs on the machines you allowed, and it only reads |
| `around.py` | Lists your Tailscale machines and devices on the home network |
| `access.py` | Lists the ways in, and scans the home network when allowed |
| `signin.py` | Signs in to Home Assistant, and keeps the key |
| `brain.py` | Turns findings into things, lines and questions |
| `peek.py` | Reads one file you clicked, on the machine it is on, and covers passwords and keys |
| `read.py` | The map as text, for the terminal and for agents |
| `logos.py` | Finds logos and keeps them fresh |
| `labels.py` | Keeps your own labels and icons |
| `known.json` | What common services and websites are |
| `atlas.py` | Commands, the local page, and the agent tools |
| `page/` | The map |
| `tests/` | Checks that the promises above are kept |

## Make it better

Ideas, fixes and forks are welcome. It is plain Python and JavaScript with no build step: change a file and run it again. Two easy places to start:

- `known.json` says what common services and websites are. Add the ones you run.
- `probe.py` finds things. It and `peek.py` are the parts that run on other machines, and they must only ever read.

Run the tests before you send a change: `python3 -m unittest discover tests`. They need nothing installed and stay off the internet.

When you report a problem, please leave out `data/`: it holds your own map. Pictures of your map show the names of your machines and projects too.

Atlas is not connected to the makers of the programs it shows. Their names and logos belong to them.

## License

MIT. See [LICENSE](LICENSE).
