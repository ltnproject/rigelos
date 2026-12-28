pragma Singleton
import QtQuick

/*
  Canonical Rigel design tokens as QML.
  Values mirror branding/tokens/rigel.tokens.json; change them there first and
  update this file in the same commit so the shell and the documentation cannot
  drift apart.
*/
QtObject {
    // Base surfaces
    readonly property color void_: "#08080D"
    readonly property color background: "#0E0F17"
    readonly property color surface: "#151624"
    readonly property color surfaceRaised: "#1C1D2E"
    readonly property color surfaceOverlay: "#23243A"
    readonly property color borderSubtle: "#2A2B42"
    readonly property color borderStrong: "#3A3C5A"

    // Text
    readonly property color textPrimary: "#F2F1FA"
    readonly property color textSecondary: "#A9A8C4"
    readonly property color textTertiary: "#75748F"

    // Accents
    readonly property color accent: "#6C5CE7"
    readonly property color accentHover: "#7F70F0"
    readonly property color accentPressed: "#5A4AD6"
    readonly property color violet: "#8B7BF0"
    readonly property color lavender: "#C4B5FD"
    readonly property color onAccent: "#FFFFFF"

    // Status
    readonly property color success: "#3FBF8F"
    readonly property color warning: "#E0A23F"
    readonly property color danger: "#E0574F"

    // State overlays
    readonly property color hoverOverlay: "#0FFFFFFF"
    readonly property color pressedOverlay: "#1AFFFFFF"
    readonly property color scrim: "#8C06060C"

    // Radii
    readonly property int radiusWindow: 14
    readonly property int radiusPanel: 18
    readonly property int radiusControl: 10
    readonly property int radiusMenu: 12

    // Spacing
    readonly property int spaceXs: 4
    readonly property int spaceSm: 8
    readonly property int spaceMd: 12
    readonly property int spaceLg: 16
    readonly property int spaceXl: 24

    // Type
    readonly property string fontUi: "Inter"
    readonly property string fontMono: "JetBrains Mono"
    readonly property int fontCaption: 11
    readonly property int fontSmall: 12
    readonly property int fontBody: 13
    readonly property int fontTitle: 17

    // Motion, in milliseconds
    readonly property int motionFast: 140
    readonly property int motionNormal: 220
    readonly property int motionSlow: 320

    // A single place to honour reduced motion.
    readonly property bool reduceMotion: false
    readonly property int effectiveMotionNormal: reduceMotion ? 0 : motionNormal
}
