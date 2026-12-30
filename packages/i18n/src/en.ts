import type { Messages } from "./index.ts";

/** Textos en inglés. El tipo obliga a que estén todas las claves del español. */
export const en: Messages = {
  "action.back": "Back",
  "action.continue": "Continue",
  "action.like": "Like",
  "action.reply": "Reply",
  "action.repost": "Repost",
  "action.retry": "Try again",
  "action.send": "Send",
  "action.withCount": "{action}, {count}",
  "error.browser": "This browser cannot keep your key safely. Update it or try another one.",
  "error.clock":
    "The list we received looks old. Check that the date and time on your device are right. If they are, try later.",
  "error.code": "That code is not typed correctly. Check it.",
  "error.codeMissing":
    "We could not find that invitation. It may have expired or not been sent yet. Ask the person who invited you.",
  "error.codeUsed":
    "That code has already been used. Ask the person who invited you for another one.",
  "error.exists": "This browser already has an account. Reload the page to see it.",
  "error.fewPeople":
    "There are still too few people on the list to create your account without it standing out. Come back later.",
  "error.locationDenied":
    "You did not allow access to your location. You can search for your zone by name.",
  "error.locationUnavailable":
    "The device could not tell where it is. Search for your zone by name.",
  "error.map": "The map we received is not the one for this version. Reload the page.",
  "error.network": "Cannot reach Social. Check your internet and try again. Nothing was lost.",
  "error.notMember": "This account is not on the list yet. Use an invitation.",
  "error.otherAccount": "Those words belong to another account.",
  "error.passkeyDenied": "The fingerprint, face or PIN was not completed. You can try again.",
  "error.passkeyUnsupported":
    "The key that was saved does not work for this. It happens with some password managers. Try again and choose this device, or continue without it.",
  "error.phrase": "The words are not right. There must be 24, in the same order.",
  "error.storage":
    "The browser does not allow saving anything. It usually happens in private or incognito mode.",
  "error.unknown": "Something went wrong. Try again. Code: {code}",
  "error.untrusted":
    "The server answered something that cannot be verified, so we did not use it. Try later.",
  "level.badge": "Level {level} of 3",
  "nav.home": "Home",
  "nav.label": "Main",
  "nav.notifications": "Notifications",
  "nav.post": "Post",
  "nav.profile": "Your account",
  "nav.search": "Search",
  "post.fromAfar": "Posting from afar",
  "scale.city": "City",
  "scale.continent": "Continent",
  "scale.country": "Country",
  "scale.global": "Global",
  "scale.label": "Where the talk is from",
  "scale.locality": "District",
  "scale.neighborhood": "Neighborhood",
  "theme.mode": "Light or dark",
  "theme.mode.dark": "Dark",
  "theme.mode.light": "Light",
  "theme.mode.system": "Same as device",
  "theme.palette": "Color",
  "theme.palette.cerros": "Hills",
  "theme.palette.cielo": "Sky",
  "theme.palette.grafito": "Graphite",
  "theme.palette.maiz": "Corn",
  "theme.palette.mora": "Berry",
  "welcome.closed.body":
    "This version is not connected to any network, so accounts cannot be created yet.",
  "welcome.closed.title": "Social is not open yet",
  "welcome.confirm.again": "See the words again",
  "welcome.confirm.body": "Look at your paper and type these four words.",
  "welcome.confirm.title": "Check your copy",
  "welcome.confirm.word": "Word {number}",
  "welcome.confirm.wrong":
    "Some of them do not match. Check your paper or look at the words again.",
  "welcome.done.from": "It works from {when}.",
  "welcome.done.look": "Choose how it looks",
  "welcome.done.renew":
    "Open Social after {when} to renew it. If you go about three months without opening it, it is paused until you come back.",
  "welcome.done.since": "It is already active.",
  "welcome.done.title": "Your account is created",
  "welcome.done.zone": "You talk from {zone}",
  "welcome.finish.go": "Finish",
  "welcome.finish.loading": "Getting ready. It is about 2 MB…",
  "welcome.finish.ready":
    "Everything is ready. When you press the button, the page may stop responding for a few seconds. That is normal: do not close it.",
  "welcome.finish.renew": "Renew",
  "welcome.finish.renewTitle": "Renew your account",
  "welcome.finish.title": "Finish your account",
  "welcome.finish.working": "Creating the proof that you are on the list…",
  "welcome.invite.already": "My account already joined from another browser",
  "welcome.invite.body": "The public list does not say which account came from this invitation.",
  "welcome.invite.check": "Check the code",
  "welcome.invite.other": "Use another code",
  "welcome.invite.title": "Use your invitation",
  "welcome.invite.use": "Join with this invitation",
  "welcome.invite.valid": "Your invitation is valid until {when}.",
  "welcome.protect.body":
    "With your fingerprint, face or device PIN you will not have to type the 24 words each time your account is renewed.",
  "welcome.protect.manager":
    "If a password manager opens, such as Bitwarden, choose to save the key on this device. Some managers do not work for this.",
  "welcome.protect.passkey": "Use fingerprint, face or PIN",
  "welcome.protect.title": "Protect your account on this device",
  "welcome.protect.without": "Continue without it",
  "welcome.protect.withoutHint":
    "You will have to type the 24 words to use your invitation and each time you renew.",
  "welcome.restore.body": "Type them in order, separated by spaces. They do not leave this device.",
  "welcome.restore.title": "Sign in with your 24 words",
  "welcome.restore.words": "Your 24 words",
  "welcome.start.body": "Social is for real people. For now you need an invitation to join.",
  "welcome.start.code": "Invitation code",
  "welcome.start.codeHint":
    "It is 8 groups of 4 letters and numbers. Ask the person who invited you.",
  "welcome.start.create": "Create my account",
  "welcome.start.haveWords": "I already have my 24 words",
  "welcome.start.title": "Talk with the people around you",
  "welcome.wait.body":
    "If your account appeared right after you joined, someone could guess it is yours. That is why we wait for other people to join.",
  "welcome.wait.check": "Check if I can now",
  "welcome.wait.title": "You need to wait a little",
  "welcome.wait.until":
    "Open Social again on {when}, or earlier if you want to try. At that time there is no one left to wait for.",
  "welcome.words.care":
    "Write them on paper, in order. Whoever has them can use your account: do not take a photo or send them in a chat.",
  "welcome.words.done": "I have copied them",
  "welcome.words.list": "Your 24 words",
  "welcome.words.title": "Copy your 24 words",
  "welcome.words.why":
    "They are the only way to get your account back if you lose this device. Nobody can give them to you again, not even us.",
  "welcome.zone.body":
    "Your posts will show this zone. You can choose a neighborhood, a district, your city or your country, and change it once every 7 days.",
  "welcome.zone.chosen": "You chose {zone}",
  "welcome.zone.license": "Social zone map, licensed under {license}. Sources:",
  "welcome.zone.none": "There is no zone with that name.",
  "welcome.zone.privacy":
    "Your exact location does not leave this device and is not saved. It is only used here, once, to suggest a zone.",
  "welcome.zone.results": "Zones found",
  "welcome.zone.search": "Search by name",
  "welcome.zone.sources": "Map data",
  "welcome.zone.suggest": "Suggest from my location",
  "welcome.zone.title": "Where do you talk from?",
  "welcome.zone.unmapped":
    "We do not have a map of where you are yet. Search for your country, or choose Global.",
  "welcome.zone.use": "Use {zone}",
  "welcome.zone.within": "{scale}, {place}",
  "zone.talkingIn": "Talking in {zone}",
};
