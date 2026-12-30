# AKS Minecraft Hosting

Apps to join our Minecraft servers. Pick your server, download its app, switch it on.

| Server | Minecraft | |
|---|---|---|
| [psychos](#psychos) | 26.4.1 | sets up mods and connects |
| [BANDITS](#bandits) | 26.2 | connects |

## psychos

<p align="center"><img src="assets/logo-white-on-black.png" alt="PSYCHOS" width="420"></p>

The app for the psychos server. It sets up your game and connects you.

### Download

| Your computer | Download |
|---|---|
| Windows | **[psychos for Windows](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/psychos-windows-x64.exe)** |
| Mac (M1 or newer) | **[psychos for Mac](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/psychos-macos-arm64.zip)** |
| Mac (older, Intel) | **[psychos for Intel Mac](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/psychos-macos-x64.zip)** |
| Linux | **[psychos for Linux](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/psychos-linux-x64)** |

### What it does

- Finds your launcher (official or TLauncher) and adds **Psychos Edition** to it.
- Installs the server's modpack. When the server changes, it updates your pack before connecting you.
- Connects you to the server.

### How to use it

**First time**

1. Close Minecraft and your launcher.
2. Open psychos and click **Install / update mods**.
3. Open your launcher and pick **Psychos-Edition**.

**Every time you play**

1. Close Minecraft, open psychos and turn the switch **on**. If the pack changed, psychos updates it first.
2. In Minecraft, go to **Multiplayer** and join **psychos**.
3. Keep the app open while you play.

**Modrinth app users:** download [psychos.mrpack](https://psychos-mods.aksisonline.com/psychos.mrpack) and import it (**Add instance > From file**). After that psychos keeps it updated too.

## BANDITS

<p align="center"><img src="assets/bandits/art.png" alt="BANDITS" width="360"></p>

The app for the BANDITS server. It only connects you: there is no modpack.

| Your computer | Download |
|---|---|
| Windows | **[BANDITS for Windows](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/bandits-windows-x64.exe)** |
| Mac (M1 or newer) | **[BANDITS for Mac](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/bandits-macos-arm64.zip)** |
| Mac (older, Intel) | **[BANDITS for Intel Mac](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/bandits-macos-x64.zip)** |
| Linux | **[BANDITS for Linux](https://github.com/aksisonline/AKS_MC_Hosting/releases/latest/download/bandits-linux-x64)** |

1. Open BANDITS and turn the switch **on**.
2. In Minecraft **26.2**, go to **Multiplayer**, click **Add Server** and enter `localhost:25566`.
3. Keep the app open while you play. Use the same username as before to keep your things.

## If something goes wrong

| Problem | Fix |
|---|---|
| Windows says it protected your PC | Click **More info**, then **Run anyway**. |
| Mac will not open the app | **System Settings > Privacy & Security > Open Anyway**. |
| Mac says the app is damaged | Open Terminal and run `xattr -cr ~/Downloads/psychos.app`. |
| Linux will not run it | Run `chmod +x psychos-linux-x64` first. |
| Your launcher is not listed | Click **Choose folder** and pick your `.minecraft` folder. |
| The game crashes on start | Move your other mods out of the `mods` folder. |
| The app says the server did not answer | The server may be off. Try again in a minute. |

For BANDITS, use `bandits` in place of `psychos` in file names.

---

Unofficial fan project, not affiliated with Mojang or Microsoft. [MIT license](LICENSE).
