# Four-finger pinch and spread

> **Experimental. Testing on other touchpad models is required.**
> Only the Goodix GXT7863 has been verified so far. Keep this feature experimental until testing on other models confirms all four actions.

In **System Settings → Trackpad → Gestures**, turn on **Four-finger pinch and spread (experimental)**.
The switch is off by default. It always uses four fingers, regardless of the **Swipe fingers** setting.

Start with an application window in front. Use your thumb and three fingers and lift all four between gestures.

| Step | Gesture | Expected result |
| --- | --- | --- |
| 1 | Spread | Windows move aside to show the desktop. |
| 2 | Pinch | The windows return to their previous positions. |
| 3 | Pinch again | Launchpad opens, or the Apps panel opens on Tahoe. |
| 4 | Spread | The panel closes and the windows stay in place. |

![Trackpad settings with Four-finger pinch and spread enabled](screenshots/trackpad-pinch-en.png)

[View the same settings in Russian](screenshots/trackpad-pinch-ru.png)

## Compatibility and testing

WacOS uses the [Windows Precision Touchpad HID collection](https://learn.microsoft.com/en-us/windows-hardware/design/component-guidelines/touchpad-windows-precision-touchpad-collection).
The touchpad must report four simultaneous contacts with distinct IDs and positions.
The recognizer compares the distances between fingers without checking the vendor or product ID.
Devices that report only three contacts cannot trigger these gestures.

Please try the four steps above, then swipe up and down to check Mission Control and App Exposé with four-finger swipes enabled.
Report the laptop and touchpad models, Windows build, driver version and any missed or unintended actions.
Omit serial numbers and device instance paths.

### Verified hardware

| Component | Tested configuration |
| --- | --- |
| Laptop | Xiaomi Book 14 |
| Touchpad | Goodix GXT7863, HID over I²C, [VID 27C6](https://usb-ids.gowdy.us/read/UD/27c6), PID `01E0` |
| Device version | `0x0902` as reported by Windows Raw Input |
| Microsoft drivers | HID input `10.0.26100.10068`, HID over I²C `10.0.26100.9818` |
| System | Windows 11 Pro 26H2 x64, build `26300.10075` |
| WacOS | Local build based on build-70, Tahoe theme, four-finger Mission Control and App Exposé enabled |
