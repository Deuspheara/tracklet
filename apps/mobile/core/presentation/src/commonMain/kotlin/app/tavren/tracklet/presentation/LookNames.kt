package app.tavren.tracklet.presentation

private val names: Map<String, () -> String> = mapOf(
    "cat" to { SharedWords.lookCat },
    "blob" to { SharedWords.lookBlob },
    "peach" to { SharedWords.lookPeach },
    "sprout" to { SharedWords.lookSprout },
    "robot" to { SharedWords.lookRobot },
    "ghost" to { SharedWords.lookGhost },
    "wink" to { SharedWords.lookWink },
    "smile" to { SharedWords.lookSmile },
    "happy" to { SharedWords.lookHappy },
    "owl" to { SharedWords.lookOwl },
    "visor" to { SharedWords.lookVisor },
    "wow" to { SharedWords.lookWow },
    "device-mobile" to { SharedWords.lookPhone },
    "bug" to { SharedWords.lookBug },
    "rocket-launch" to { SharedWords.lookRocket },
    "globe" to { SharedWords.lookGlobe },
    "palette" to { SharedWords.lookPalette },
    "hard-drives" to { SharedWords.lookServers },
    "lightbulb" to { SharedWords.lookBulb },
    "image" to { SharedWords.lookPicture },
    "lock" to { SharedWords.lookLock },
    "chat-circle" to { SharedWords.lookBubble },
    "megaphone" to { SharedWords.lookMegaphone },
    "star" to { SharedWords.lookStar },
    "#3c7fdd" to { SharedWords.lookBlue },
    "#573cdd" to { SharedWords.lookIndigo },
    "#b43cdd" to { SharedWords.lookPurple },
    "#dd3c8c" to { SharedWords.lookPink },
    "#dd643c" to { SharedWords.lookOrange },
    "#ddb43c" to { SharedWords.lookYellow },
    "#71dd3c" to { SharedWords.lookGreen },
    "#3cddb4" to { SharedWords.lookTurquoise },
    "#3cb4dd" to { SharedWords.lookCyan }
)

/** What a screen reader says for a choice of character, face, project icon or colour. */
fun lookName(choice: String): String = names[choice.lowercase()]?.invoke() ?: choice
