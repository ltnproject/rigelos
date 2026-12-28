import QtQuick

/*
  Control center: the popover that holds the toggles and sliders the menu bar
  status items link to. It is a normal Wayland popup surface, not a layer
  surface, so it dismisses on outside click.

  State is mirrored from the platform services (NetworkManager, BlueZ,
  PipeWire, logind) by the shell backend; writing a property here only emits
  intent.
*/
Item {
    id: root

    property bool wifiEnabled: true
    property bool bluetoothEnabled: true
    property bool nightLightEnabled: false
    property bool doNotDisturb: false
    property real brightness: 0.72
    property real volume: 0.45
    property string wifiNetwork: "Rigel-5G"
    property int batteryPercent: 82

    signal wifiToggled(bool enabled)
    signal bluetoothToggled(bool enabled)
    signal nightLightToggled(bool enabled)
    signal doNotDisturbToggled(bool enabled)
    signal brightnessChanged(real value)
    signal volumeChanged(real value)
    signal settingsRequested()

    implicitWidth: 320
    implicitHeight: contentColumn.height + Theme.spaceLg * 2

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusPanel
        color: Qt.rgba(0.086, 0.09, 0.14, 0.96)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.09)
    }

    component ToggleTile: Rectangle {
        id: tile
        property string title: ""
        property string subtitle: ""
        property bool active: false
        property string glyph: ""
        signal toggled()

        width: (contentColumn.width - Theme.spaceSm) / 2
        height: 64
        radius: Theme.radiusControl
        color: active ? Theme.accent : Theme.surfaceOverlay
        border.width: 1
        border.color: active ? Theme.accentHover : Theme.borderSubtle
        Behavior on color {
            ColorAnimation { duration: Theme.effectiveMotionNormal }
        }

        Column {
            anchors.left: parent.left
            anchors.leftMargin: Theme.spaceMd
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2

            Text {
                text: tile.title
                color: tile.active ? Theme.onAccent : Theme.textPrimary
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontBody
                font.weight: Font.DemiBold
            }
            Text {
                text: tile.subtitle
                color: tile.active ? Qt.rgba(1, 1, 1, 0.72) : Theme.textTertiary
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontCaption
                elide: Text.ElideRight
                width: tile.width - Theme.spaceMd * 2 - 20
            }
        }

        Text {
            anchors.right: parent.right
            anchors.rightMargin: Theme.spaceMd
            anchors.verticalCenter: parent.verticalCenter
            text: tile.glyph
            color: tile.active ? Theme.onAccent : Theme.textSecondary
            font.pixelSize: 15
        }

        MouseArea {
            anchors.fill: parent
            onClicked: tile.toggled()
        }
    }

    component LevelSlider: Item {
        id: sliderRoot
        property real value: 0.5
        property string glyph: ""
        signal moved(real value)

        width: contentColumn.width
        height: 30

        Text {
            id: sliderGlyph
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            text: sliderRoot.glyph
            color: Theme.textSecondary
            font.pixelSize: 13
        }

        Rectangle {
            id: track
            anchors.left: sliderGlyph.right
            anchors.leftMargin: Theme.spaceMd
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 6
            radius: 3
            color: Theme.surfaceOverlay

            Rectangle {
                width: parent.width * Math.max(0, Math.min(1, sliderRoot.value))
                height: parent.height
                radius: parent.radius
                color: Theme.lavender
            }

            Rectangle {
                x: track.width * Math.max(0, Math.min(1, sliderRoot.value)) - 6
                anchors.verticalCenter: parent.verticalCenter
                width: 12
                height: 12
                radius: 6
                color: Theme.textPrimary
            }

            MouseArea {
                anchors.fill: parent
                anchors.margins: -8
                onClicked: (mouse) => {
                    sliderRoot.value = Math.max(0, Math.min(1, mouse.x / track.width))
                    sliderRoot.moved(sliderRoot.value)
                }
                onPositionChanged: (mouse) => {
                    if (pressed) {
                        sliderRoot.value = Math.max(0, Math.min(1, mouse.x / track.width))
                        sliderRoot.moved(sliderRoot.value)
                    }
                }
            }
        }
    }

    Column {
        id: contentColumn
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Theme.spaceLg
        spacing: Theme.spaceSm

        Row {
            spacing: Theme.spaceSm

            ToggleTile {
                title: "Wi-Fi"
                subtitle: root.wifiEnabled ? root.wifiNetwork : "Off"
                glyph: "\u25E0"
                active: root.wifiEnabled
                onToggled: root.wifiToggled(!root.wifiEnabled)
            }

            ToggleTile {
                title: "Bluetooth"
                subtitle: root.bluetoothEnabled ? "On" : "Off"
                glyph: "\u16DF"
                active: root.bluetoothEnabled
                onToggled: root.bluetoothToggled(!root.bluetoothEnabled)
            }
        }

        Row {
            spacing: Theme.spaceSm

            ToggleTile {
                title: "Night light"
                subtitle: root.nightLightEnabled ? "Warm" : "Off"
                glyph: "\u263E"
                active: root.nightLightEnabled
                onToggled: root.nightLightToggled(!root.nightLightEnabled)
            }

            ToggleTile {
                title: "Focus"
                subtitle: root.doNotDisturb ? "Muted" : "Allowed"
                glyph: "\u25D4"
                active: root.doNotDisturb
                onToggled: root.doNotDisturbToggled(!root.doNotDisturb)
            }
        }

        LevelSlider {
            glyph: "\u2600"
            value: root.brightness
            onMoved: (value) => root.brightnessChanged(value)
        }

        LevelSlider {
            glyph: "\u266A"
            value: root.volume
            onMoved: (value) => root.volumeChanged(value)
        }

        Rectangle {
            width: contentColumn.width
            height: 1
            color: Theme.borderSubtle
        }

        Item {
            width: contentColumn.width
            height: 28

            Text {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                text: "Battery " + root.batteryPercent + "%"
                color: Theme.textSecondary
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontSmall
            }

            Text {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: "Settings\u2026"
                color: Theme.lavender
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontSmall
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.settingsRequested()
            }
        }
    }
}
