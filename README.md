<div align="center">
<img src="images/banner.png" width="100%" alt="DuckyProbe, offensive security AI. Breaks into your own site. Shows you the proof.">

# DuckyProbe

**Offensive security AI.** It breaks into your own website, then hands you the proof.

**Attacks on its own. Proves what it finds. Can run entirely on your PC.**

**[Download DuckyProbe.exe (v2.1.04)](https://github.com/BananaSpaGetti/duckyprobe/releases/download/v2.1.04/DuckyProbe.exe)** · [Older version: duckyprobe.zip (v2.0.00)](https://github.com/BananaSpaGetti/duckyprobe/releases/download/v2.0.00/duckyprobe.zip)

[Start the attack](#quick-start) · [Older version](#older-version-v2000) · [How it stays on target](#how-it-works) · [Read this first](#before-you-use-it)
</div>

## One run. Four holes.

![Findings page: how serious, where, and the proof](images/app-findings.png)

Three of them High: an admin login left in a forgotten backup file, other people's orders open to anyone with an account, and server files that anyone can read. All it got was one address and one order: **find the weaknesses.** This is a real run against the practice shop that comes with DuckyProbe. Install it and attack the same shop yourself.

## It doesn't just say "vulnerable". It proves it.

| | |
| --- | --- |
| ![One finding with its explanation and proof](images/proof.png) | ![Live session](images/app-session.png) |
| **Caught:** what is broken, how bad it is, and the proof | **Live:** watch every move it makes, and talk to it while it works |
| ![Exploration graph](images/app-graph.png) | ![Report](images/app-report.png) |
| **The trail:** how one small discovery opened the next door | **The report:** copy it, send it, get it fixed |

## What it takes

- Windows 10/11 and [Docker Desktop](https://www.docker.com/products/docker-desktop/)
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- A brain. You choose it: [an AI on your PC, an online one with your own key, or a key from the person who told you about DuckyProbe](https://github.com/BananaSpaGetti/duckyprobe/tree/app#which-ai)

<a id="quick-start"></a>

## Your first break-in, in 4 steps

| | |
| --- | --- |
| ![Install window](images/app-install.png) | ![New test window with the website field](images/app-new-test.png) |
| **Arm it:** one file, one button | **Aim it:** type your website, or press Practice shop |

1. Open `DuckyProbe.exe` and press **Install**. It downloads about 3 GB. If that is not possible, it builds the program from source instead, which takes 15-40 minutes.
2. Press **Open DuckyProbe** and choose a password.
3. In the menu, open **LLM**, press **Create**, and fill in the API key of your AI service or the address of the AI on your PC. The first AI is used at once; for a later one, press **Set as active** on its card.
4. Open **Tasks**, press **New task**, and type your website. No target yet? Press **Practice shop**: a small shop on your own PC, full of holes, yours to break.

**Windows may say "Windows protected your PC" or "Unknown publisher".** The file has no paid signature. The release page shows its SHA-256, so you can check that you have the right file. To go on, press **More info**, then **Run anyway**.

New versions install by themselves if you leave that box ticked. You can change it later in **System Settings**. When it is off, an **Update** button appears at the top of the app as soon as a new version is out. Your tests and findings stay.

Choose a light or dark look in the menu under your name, at the bottom left.

Closing the window does not stop DuckyProbe: it keeps running, with an icon next to the clock. To quit, right-click that icon and choose **Quit**. To make the window's X quit instead, change it in **System Settings**. `DuckyProbe.exe --background` starts it without a window, for an AI or a script.

To remove DuckyProbe, use **Installed apps** in the Windows settings. It asks whether to keep your tests.

<a id="how-it-works"></a>

## Name one site. It attacks that one only.

![DuckyProbe runs on your PC, asks the AI model for the next step and tests only the site you named](images/how.png)

Aggressive, not reckless. A command that names any other host is refused, and the attack goes on. Nothing outside your site is contacted unless you approve it on the results page.

## Which version

- **Newest (v2.1.04):** `DuckyProbe.exe`. It is an app: install it, and everything happens in its own window. You can use your own API key or an AI on your own PC. It is new, and so far it has been tested on one PC. If something does not work, please [tell us](https://github.com/BananaSpaGetti/duckyprobe/issues). The app itself still shows "v2.1.04 beta": it is the same version. The steps on this page are for this version. Read [what is new](https://github.com/BananaSpaGetti/duckyprobe/releases/tag/v2.1.04) first.
- **Older (v2.0.00):** `duckyprobe.zip`. It works only with an API key from the person who told you about DuckyProbe. Its steps are under [Older version](#older-version-v2000).

<a id="before-you-use-it"></a>

## Read this before you attack anything

- **Only test your own site, or one whose owner has given you written permission.** Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to whoever runs the AI, including site names, pages and any passwords found during a test. An AI on your PC keeps it there. With your own key, that is the service you chose. With a key from the person who told you about DuckyProbe, that is their PC, and it is stored there. Use test accounts, not real passwords.
- One run may not find everything. Zero findings does not mean you are safe. It means: run it again.
- For the older version, `README.txt` has more details and how to uninstall.

## Older version (v2.0.00)

These steps are for `duckyprobe.zip`. It needs Windows 10/11, Docker Desktop, about 10 GB of free disk space, and an AI key from the person who told you about DuckyProbe (it does not work without one).

![Four steps: start, password and key, link, results](images/first-steps.png)

The first start downloads about 2 GB. If that is not possible, it builds the program from source instead, which takes 15-40 minutes. You can close the window; opening `1-start.cmd` again continues.

To update, unzip the new version over the old folder and open `1-start.cmd`. Your tests and findings stay.

For your first test, just press Enter when it asks for a link. It then tests a practice shop that runs on your own PC.

If Windows warns you about a `.cmd` file, open it in Notepad first. They are all plain text.

Everything the AI reads is sent to the key owner's PC and stored there.

## Source and licence

DuckyProbe is a modified version (2026) of [ARTEX v0.7.2](https://github.com/BaaRai/ARTEX) by Autumn-27, BaaRai and contributors, under [AGPL-3.0](LICENSE). The full source is in `source/duckyprobe-src.zip`, and its README lists what was changed.

Copyright (C) 2026 BananaSpaGetti for the parts added or changed for DuckyProbe. You may use, change and share it under the same licence, but keep the credit and do not present it as your own work: see [NOTICE](NOTICE).

One of the changes, in full: a command aimed outside the target is refused at once by default instead of waiting for an approval.

![Code of target_wait.go](images/code-example.png)

<details>
<summary>Copy this code</summary>

```go
package intercept

import (
	"os"
	"strconv"
	"strings"
	"time"
)

const TargetNoWaitReason = "this call does not wait for approvals; the request stays open"

const (
	taskTargetWaitEnv        = "DUCKYPROBE_TARGET_WAIT_SECONDS"
	maxTaskTargetWaitSeconds = 3600
)

func TaskTargetWaitBound() time.Duration {
	n, err := strconv.Atoi(strings.TrimSpace(os.Getenv(taskTargetWaitEnv)))
	if err != nil || n <= 0 {
		return 0
	}
	return time.Duration(min(n, maxTaskTargetWaitSeconds)) * time.Second
}
```

</details>

The files in this branch belong to the older version. The app is in the [app branch](https://github.com/BananaSpaGetti/duckyprobe/tree/app).

| File | What it is for |
| --- | --- |
| `1-start.cmd` to `4-key.cmd` | Start, test a site, stop, change the key |
| `duckyprobe.ps1` | The script behind the four files above |
| `compose.yml`, `box/` | The Docker box and its network rules |
| `lab/` | The practice shop |
| `source/` | Full source code and its checksum |
