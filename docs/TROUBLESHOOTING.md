# Troubleshooting

[Setup](../SETUP.md) · [Usage](USAGE.md) · [Updates](UPDATES.md)

| Problem | Next step |
| --- | --- |
| Everything is silent locally | Choose your headphones, check the clip volume and refresh the devices in the selection menu. |
| Only the voice is missing | Check the microphone switch, level and Windows microphone access. Start at 100%. |
| **Headphones only** | Click **Start mix**. Monitor alone does not send a mix. |
| **Set up** stays visible | Click **Video** next to the step and follow the clip. Check Equalizer APO and the selected capture device in the Device Selector. |
| **Setup failed** | Up to version 0.4.0 the setup stopped on every fresh Windows, because Windows blocks scripts by default. It also stopped on the example that Equalizer APO puts into `config.txt`. Install a newer version. The reason for other failures is in `%TEMP%\fono-setup.log`. |
| **Equalizer APO has its own filters** | Fono does not change your `config.txt`. Add the line `Include: Fono-Direct.txt` at the end yourself and click **Set up** again. |
| **Live · Direct**, but Discord only hears the voice | Compare the input devices, turn on Windows audio enhancements and turn off **Bypass System Audio Input Processing** in Discord. Raw mode and exclusive access can bypass effects. |
| Clips cut out | Turn off noise suppression and automatic gain control in Discord as a test. |
| Cable is missing | Enable both ends of the cable and refresh the device list. Only complete, unambiguous pairs appear. |
| **Waiting for device** | Reconnect the same device. The mix continues by itself. Or choose another device, or click **Stop mix**. |
| Monitor is delayed | Try wired or USB headphones to compare. |
