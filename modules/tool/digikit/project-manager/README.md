# Project Manager

Inspect the current project on the device and browse the device's projects in Workbench. Both views are read-only.

- On the device, open **DIGIKIT > Project Manager** (SETTINGS > DIGIKIT) to see the current project's slot, name, and digikit save status. Press **NO** to close the screen.
- In Workbench, open **Project Manager** and select a project to see its save stamp and the modules recorded in its digikit data. The list marks the current project. Choose **More projects** to load the next page.

The device shows **PROJECT DATA NOT SAVED** when a project file cannot be read or moved. The Workbench app cannot download or delete that file. From the digikit repository, `mise run dk:store -- --port Digitakt mv projects/003-NAME.dkp NAME.old` moves it out of the way (`ls projects` lists the files; `rm` deletes one).

Project Manager requires the digikit UI and project services.
