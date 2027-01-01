# Security

The program for the PC reads the files of a game and writes a disc image. It does not use the network, asks for no password and needs no administrator. What could go wrong is that a damaged or hostile file, for instance from a mod, makes it do something other than refuse it.

If you find something like that, please do not write it into a public issue. Use "Report a vulnerability" under the Security tab of this repository. Say which version you have and how the file is made, and do not attach files of the game.

Only the newest version gets corrections. This is a project of one person, so an answer can take some days.

How the readers of files are tried with damaged input is in [docs/quality.md](docs/quality.md) and [fuzz](fuzz).
