## #5202 - Settings About and release credits

List public GitHub logins in case-insensitive alphabetical order. Each
contribution earns the same credit. Use the logins as the only data in the
manifest. The app can derive each profile link from its login. Contribution
counts, display names and email addresses add data that the list does not
need. The maintainer has a separate line. The contributing guide explains
how to request exclusion from future releases.

Refresh the manifest in the release branch with the notes and changelog.
Keep it under `assets/ui/` so the existing package paths copy the same file.
The binary embeds the file and can show credits offline. This avoids a
GitHub request or credential in the application. A different credit source
would change the refresh command and its test. A change to the manifest
format would also change the About reader.
