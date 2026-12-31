# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Obar: what they will notice, in plain words.

## 0.2.2
- A click on the NVIDIA icon among the apps in the background opens the NVIDIA App. The menu of icons that cannot be reached any other way now has “Open” in it.
- The icon of Intel Graphics Software no longer multiplies over time.
- Apps in the background are compared with what Windows has every few seconds: icons that are gone disappear by themselves, new ones turn up by themselves, and one that appears twice is shown once.
- An app that changes the number of its icon keeps its pin.
- Icons that cannot be told about a click open the app they belong to, if it can be found; otherwise Obar's menu opens.

## 0.2.1
- Every app in the background is there again. Some do not send their icon a second time when Obar starts after them, such as NVIDIA, Creative Cloud and the Riot Client. Obar now asks Windows for them and remembers them.
- Apps without an icon of their own in the background show that of the program, and without a description its name.
- Win+B always shows all apps in the background.
- The calendar above the quick settings keeps its size. The list shows the whole month, the timeline one week and more of the day. What does not fit in the list is counted, and a click shows it.
- As on the Windows taskbar: Win+0 is the tenth app, a middle click reaches apps in the background, and a right click on the clock or on the sound and network icons leads to their settings. Point at them to see the full date, the network and the volume. A sign shows when an app uses your location.
- The clock on the bar can show seconds, and up to three other cities can be told above the calendar and when you point at the clock. Both are under Settings, General.
- The buttons some apps put under the picture of their window were missing. They are there now, also those that have only a picture.

## 0.2.0
- A click on a notification opens the right conversation, also in Discord and many other apps.
- Notifications no longer push each other away. They take turns on the island, and several from one person become one with a number. The list keeps those of one sender together.
- Reminders are not lost: your own appointments are told also during focus and do not disturb, with “In 5 min” to be reminded again. They stay in the list until you have seen to them.
- When focus or do not disturb ends, the island says how many notifications you missed and from which apps. Click to see them.
- The clipboard list is encrypted on the disk for your Windows account. Text that looks like a password or a key is not remembered; you can switch that off under Settings, Privacy.
- Places in Vietnam have their names from after the merger, with all accents, and are found without a network. The old names still find them.
- Start opens faster and is calmer: all apps in one even grid, with the letters in a column on the right. Click a letter to go there.
- Pin apps in Start: right-click an app, “Pin to Start”. Drag to change the order, or drop one app on another to make a folder.
- The island speaks for the system. An app begins to use the microphone or camera: it says which one, and a click silences the microphone for every app. A USB drive is plugged in: open it, or eject it safely. A program stops responding: wait for it, or end it after a second click. Each can be switched off under Settings, Island.
- Click Bluetooth headphones or speakers to connect or disconnect them. Night light switches in place.
- Quick settings are tidier: “Network” is only there on a cable, and the volume of each app has one place. The calendar is now above them, so the switches are close to the bar and stay put.
- “Tonight at 8:30” is 20:30. Timers understand `1h30`, `.5h` and `1:30:00`.
- Login codes copied from Obar stay out of the clipboard history of Windows.
- Fixed: Wi-Fi with a name in other letters or a key of 64 digits; “Sleep” on newer computers; settings lost while another program holds their file; copies missed while the clipboard is busy; dates taken for sums; files just made that were not found.

## 0.1.0
The first version of Obar, formerly Orangebar. Setup removes the old Orangebar and keeps your settings.

- A floating glass bar in place of the Windows 11 taskbar. When you quit or remove Obar, the taskbar comes back.
- The island at the top: music and lyrics, notifications, answers to messages, timers, how far a download or a copy is. Pull it up to put it away; for five seconds the pointer does not call it back.
- Start and search: apps, files on all disks, sums, units such as `5 km to mi`. One slip of the fingers is forgiven.
- The clipboard remembers text, pictures and files. Pictures are found by the words in them.
- Deleted something by mistake? “Undo” is there for six seconds.
- Weather, calendars, to-dos, do not disturb by the clock.
- Eight colour schemes and five typefaces. Every page of Settings can go back to how it came.
- One switch keeps Obar offline: Settings, Privacy.
- Vietnamese and English. When there is a new version on GitHub, Obar tells you and updates itself.
