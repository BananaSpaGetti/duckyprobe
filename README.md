<div align="center">
<img src="images/logo.svg" width="96" alt="DuckyProbe logo">

# DuckyProbe

An AI that looks for security weaknesses in your own website.

**[Try the new app (v2.1.03 beta)](https://github.com/BananaSpaGetti/duckyprobe/releases/download/v2.1.03/DuckyProbe.exe)** · **[Download duckyprobe.zip (v2.0.00)](https://github.com/BananaSpaGetti/duckyprobe/releases/latest/download/duckyprobe.zip)**

[How to start the app](https://github.com/BananaSpaGetti/duckyprobe/tree/app#quick-start) · [How to start the zip](#quick-start) · [How it works](#how-it-works) · [Before you use it](#before-you-use-it)
</div>

![Findings page: how serious, where, and the proof](images/app-findings.png)

## Versions

- **Beta (v2.1.03):** `DuckyProbe.exe`. It is an app: install it, and everything happens in its own window. You can use your own API key or an AI on your own PC. It is still being tested, so some things may not work yet. Read [how to start the app](https://github.com/BananaSpaGetti/duckyprobe/tree/app#quick-start) and [what is new](https://github.com/BananaSpaGetti/duckyprobe/releases/tag/v2.1.03) first.
- **Released (v2.0.00):** `duckyprobe.zip`. It works only with an API key from the person who told you about DuckyProbe. The steps on this page are for this version.

## You need

- Windows 10/11 and [Docker Desktop](https://www.docker.com/products/docker-desktop/)
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- An AI key from the person who told you about DuckyProbe (it does not work without one)

## Quick start

![Four steps: start, password and key, link, results](images/first-steps.png)

The first start downloads about 2 GB. If that is not possible, it builds the program from source instead, which takes 15-40 minutes. You can close the window; opening `1-start.cmd` again continues.

To update, unzip the new version over the old folder and open `1-start.cmd`. Your tests and findings stay.

For your first test, just press Enter when it asks for a link. It then tests a practice shop that runs on your own PC.

If Windows warns you about a `.cmd` file, open it in Notepad first. They are all plain text.

## How it works

![DuckyProbe runs on your PC, asks the AI model for the next step and tests only the site you named](images/how.png)

A command that names any other host is refused, and the test goes on. Nothing outside your site is contacted unless you approve it on the results page.

## What you get

The pictures on this page show a real test of the practice shop that comes with DuckyProbe.

| | |
| --- | --- |
| ![One finding with its explanation and proof](images/proof.png) | ![Live session](images/app-session.png) |
| **Finding:** what is wrong, and the proof | **Sessions:** follow what the AI does, and talk to it |
| ![Exploration graph](images/app-graph.png) | ![Report](images/app-report.png) |
| **Graph:** how one discovery led to the next | **Report:** a summary to copy and share |

## Before you use it

- **Only test your own site, or one whose owner has given you written permission.** Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to the key owner's PC and stored there, including site names, pages and any passwords found during a test. Use test accounts, not real passwords.
- One run may not find everything. No findings does not mean the site is safe.
- `README.txt` has more details and how to uninstall.

## Source and licence

DuckyProbe is a modified version (2026) of [ARTEX v0.7.2](https://github.com/BaaRai/ARTEX) by Autumn-27, BaaRai and contributors, under [AGPL-3.0](LICENSE). The full source is in `source/duckyprobe-src.zip`, and its README lists what was changed.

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

| File | What it is for |
| --- | --- |
| `1-start.cmd` to `4-key.cmd` | Start, test a site, stop, change the key |
| `duckyprobe.ps1` | The script behind the four files above |
| `compose.yml`, `box/` | The Docker box and its network rules |
| `lab/` | The practice shop |
| `source/` | Full source code and its checksum |
