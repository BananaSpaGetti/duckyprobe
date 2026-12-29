DuckyProbe: an AI that looks for security weaknesses in your own website

How it works
- The program runs on your PC and tests from your connection.
- The thinking part (the AI model) runs on the key owner's PC.

You need
- Windows 10/11 and Docker Desktop
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- An AI key from the person who told you about DuckyProbe

How to use it
1. Unzip, then double-click 1-start.cmd
   The first run downloads about 2 GB and unpacks it. If the download is not possible, it builds the program from source, which takes 15-40 minutes. Then choose your own password and paste the key.
2. Double-click 2-test.cmd and enter the link of the site.
   First try: just press Enter to test a practice shop on your own PC.
3. See the results at http://127.0.0.1:8790 (sign in with your password)
4. To stop: 3-stop.cmd
   To change the key: 4-key.cmd
5. To update: unzip the new version over this folder, then double-click 1-start.cmd. Your tests and findings stay.

Before you use it
- Only test your own site, or one whose owner has given you written permission. Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to the key owner's PC and stored there, including site names, pages and any passwords found during a test.
- Use test accounts, not real passwords.
- The scope of a test is the whole host name: every port and all its subdomains.
- The web page may list approvals as "pending". You do not have to click them: the command was refused and the test went on. Approve only addresses that belong to your own site.
- Sites on your home network cannot be tested, only sites that are open on the internet, and the practice shop.
- If the key owner's PC is off, the AI does not answer.
- If another program uses port 8790: create port.txt in this folder with another number, for example 8795.
- To uninstall: open PowerShell in this folder, run docker compose down -v --rmi all, then delete this folder. Docker's build cache may remain.

Source: a modified version (2026) of ARTEX v0.7.2 by Autumn-27, BaaRai and contributors (AGPL-3.0). The full source code is in the source folder.
