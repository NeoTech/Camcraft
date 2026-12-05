## #5396 - library location

- Chosen: the preference `componentLibraryDir` holds a folder; the file name stays `components.camcomponents`. Reason: the same shape as the env override and the folder seam that the tests use. Dropped: a free file name.
- Chosen: a new folder without a library file gets a copy of the user's own entries; the old file stays as it was. Dropped: a second "start empty" button (the old file is not touched, and "Default location" returns to it).
- Chosen: a library file in the new folder that does not read refuses the change by name; the old place stays.
- Dropped: the Preferences-page control. The button sits in the library dialog (`Change location...`); the preference key is read at start.
- Chosen: a relative `componentLibraryDir` in the preferences file is ignored at load, with a note.
