# deconflict Backlog

Next things to implement:

- [ ] when I use deconflict for /etc and there is a pacnew, I can open meld to view changes. We could use shift+G to open in "write" mode - and this includes checking write permissions for both files and use some gui sudo to start the diff tool as root.
- [ ] after I used e.g. meld to merge things, I updated the original file. When a launched tool exits, deconflict should re-check this conflict group and update cached data, especially also recommendation -> it's very likely when the user changed one of the files, that this is the one to keep. We should have a distinct file state or recommendation type for this like e.g. "just edited"
