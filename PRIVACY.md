# beamdump privacy policy

*Effective December 11, 2026. Publisher: Parker Wahle, regulad@regulad.xyz.*

beamdump gives Windows a speaker that plays nowhere: what programs play to it goes nowhere.

## What programs play stays on this computer

beamdump doesn't record, keep, or send what programs play to its speaker. It only measures how loud it was, and writes that to its own log on this computer.

## Diagnostics

To find and fix problems, beamdump's releases send crash reports and diagnostics (a build of beamdump from its source code sends none) to Sentry (Functional Software, Inc., sentry.io), a service that stores them on our behalf, in the United States:

- **Errors and crash reports:** what went wrong and where in beamdump's code, with what beamdump did just before.
- **Usage statistics:** when beamdump starts and stops.
- **This computer:** beamdump's version, the Windows version, the processor, the amount of memory, and the processor's architecture.

beamdump doesn't send names (yours, this computer's, or your audio devices'), user or device IDs, network (MAC or IP) addresses, or anything else that identifies you or your devices, and our diagnostics service is set not to store IP addresses. It does note roughly where each report came from (the city, region, and country), which it works out from the connection before discarding the address.

This is used only to diagnose and improve beamdump. It isn't sold, shared for advertising, or combined with other data. Sentry keeps it for up to 90 days.

## Turning diagnostics off

Set the environment variable `DO_NOT_TRACK` to `1` (any value but empty, `0` or `false` will do), and beamdump sends nothing. beamdump's service reads only the system's environment variables, not yours: set it as a system variable, and restart the service or Windows.

## Children

beamdump isn't directed at children and doesn't knowingly collect children's personal information.

## Contact

Questions: regulad@regulad.xyz.

## Changes

<!-- LTeX: rules-=THIS_NNS rules-=THIS_NNS_VB -->
We'll update this page, and its effective date, if any of this changes.
<!-- LTeX: rules#=THIS_NNS rules#=THIS_NNS_VB -->
