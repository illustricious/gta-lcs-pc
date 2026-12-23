-- "Install GTA LCS.app": native dialogs and a progress bar over installer.sh. No Terminal window.
property dialogTitle : "GTA LCS Installer"

on run
	set tool to "bash " & quoted form of (POSIX path of (path to me) & "Contents/Resources/installer.sh")

	if (do shell script "xcode-select -p >/dev/null 2>&1 && echo yes || echo no") is "no" then
		do shell script "xcode-select --install >/dev/null 2>&1 || true"
		display dialog "Apple's Command Line Tools are needed. Install them in the window that just opened, then open this installer again." buttons {"OK"} default button 1 with title dialogTitle
		return
	end if

	set found to do shell script tool & " check"
	display dialog "This builds GTA: Liberty City Stories on this Mac from YOUR OWN Android copy of the game. It needs about 6 GB of free space and 10-30 minutes." & return & return & found buttons {"Cancel", "Continue"} default button "Continue" cancel button "Cancel" with title dialogTitle

	set fromPhone to "My Android phone over USB (ADB)"
	set fromBundle to "An .apkm bundle"
	set fromMerged to "One merged .apk"
	set fromSplit to "A folder with split APKs"
	set choice to choose from list {fromPhone, fromBundle, fromMerged, fromSplit} with title dialogTitle with prompt "Where should the game come from?" default items {fromBundle}
	if choice is false then return
	set source to item 1 of choice

	if source is fromPhone then
		display dialog "On the phone, turn on USB debugging (Developer options), connect it with a cable, and tap Allow when the phone asks." buttons {"Cancel", "Continue"} default button "Continue" cancel button "Cancel" with title dialogTitle
		set args to "--adb"
	else if source is fromBundle then
		set args to "--apkm " & quoted form of (POSIX path of (choose file with prompt "Choose your .apkm file"))
	else if source is fromMerged then
		set args to "--apk " & quoted form of (POSIX path of (choose file with prompt "Choose the merged .apk (arm64 libraries and game data in one file)"))
	else
		set args to "--apks " & quoted form of (POSIX path of (choose folder with prompt "Choose the folder with base.apk, split_config.arm64_v8a.apk and split_data_main.apk"))
	end if

	-- the current release has no radio music; the old expansion file adds it (the phone is searched for it by itself)
	if source is not fromPhone then
		set answer to display dialog "Do you also have the old main.*.obb file? It adds the radio stations." buttons {"Skip", "Choose .obb"} default button "Skip" with title dialogTitle
		if button returned of answer is "Choose .obb" then set args to args & " --obb " & quoted form of (POSIX path of (choose file with prompt "Choose main.*.com.rockstargames.gtalcs.obb"))
	end if

	do shell script tool & " start " & args
	set progress total steps to 100
	set progress completed steps to 0
	set progress description to "Installing GTA: Liberty City Stories"
	try
		repeat
			delay 2
			set now to paragraphs of (do shell script tool & " status")
			set progress completed steps to (item 1 of now) as integer
			set progress additional description to item 2 of now
			if item 3 of now is not "running" then exit repeat
		end repeat
	on error message number code
		do shell script tool & " stop"
		error message number code
	end try

	if item 3 of now is "ok" then
		set answer to display dialog "Installed. \"GTA Liberty City Stories\" is in the Applications folder of your home folder." buttons {"Close", "Play"} default button "Play" with title dialogTitle
		if button returned of answer is "Play" then do shell script "open \"$HOME/Applications/GTA Liberty City Stories.app\""
	else
		set answer to display dialog "The installation failed." buttons {"Close", "Show log"} default button "Show log" with title dialogTitle
		if button returned of answer is "Show log" then do shell script "open -e \"$HOME/.local/share/lcs/installer-app.log\""
	end if
end run
