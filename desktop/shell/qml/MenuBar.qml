import QtQuick

/*
  The Rigel menu bar: logo, application menus on the left, status items on the
  right. It is a layer-shell surface pinned to the top of the output and reserves
  that strip from the compositor's usable area.

  All state is supplied by the shell backend over D-Bus; nothing here talks to
  hardware directly.
*/
Item {
    id: root

    property string applicationName: "Rigel Files"
    property var menus: ["File", "Edit", "View", "Go", "Window", "Help"]
    property bool networkConnected: true
    property bool bluetoothEnabled: true
    property int batteryPercent: 82
    property bool batteryCharging: true
    property string clockText: Qt.formatTime(new Date(), "ddd d MMM  HH:mm")
    property bool controlCenterOpen: false

    signal menuActivated(string menu, var anchor)
    signal controlCenterRequested()
    signal spotlightRequested()

    implicitHeight: 28
    height: 28

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0.055, 0.059, 0.09, 0.72)

        // A single hairline instead of a full border keeps the bar calm.
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Theme.borderSubtle
            opacity: 0.6
        }
    }

    Row {
        id: leftCluster
        anchors.left: parent.left
        anchors.leftMargin: Theme.spaceMd
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.spaceMd

        // Rigel mark, simplified to the star glyph for small sizes.
        Item {
            width: 16
            height: 16
            anchors.verticalCenter: parent.verticalCenter

            Text {
                anchors.centerIn: parent
                text: "\u2726"
                color: Theme.lavender
                font.pixelSize: 15
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.spotlightRequested()
            }
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.applicationName
            color: Theme.textPrimary
            font.family: Theme.fontUi
            font.pixelSize: Theme.fontBody
            font.weight: Font.DemiBold
        }

        Repeater {
            model: root.menus
            delegate: Text {
                required property string modelData
                anchors.verticalCenter: parent.verticalCenter
                text: modelData
                color: menuMouse.containsMouse ? Theme.textPrimary : Theme.textSecondary
                font.family: Theme.fontUi
                font.pixelSize: Theme.fontBody

                MouseArea {
                    id: menuMouse
                    anchors.fill: parent
                    anchors.margins: -4
                    hoverEnabled: true
                    onClicked: root.menuActivated(modelData, parent)
                }
            }
        }
    }

    Row {
        id: rightCluster
        anchors.right: parent.right
        anchors.rightMargin: Theme.spaceMd
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.spaceLg

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.networkConnected ? "\u25CF" : "\u25CB"
            color: root.networkConnected ? Theme.success : Theme.textTertiary
            font.pixelSize: 10
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "BT"
            color: root.bluetoothEnabled ? Theme.textPrimary : Theme.textTertiary
            font.family: Theme.fontUi
            font.pixelSize: Theme.fontCaption
            font.weight: Font.Medium
        }

        // Battery pill
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 22
            height: 11
            radius: 3
            color: "transparent"
            border.width: 1
            border.color: Theme.textSecondary

            Rectangle {
                x: 2
                y: 2
                width: Math.max(2, (parent.width - 6) * root.batteryPercent / 100)
                height: parent.height - 4
                radius: 1
                color: root.batteryPercent > 20 ? Theme.textPrimary : Theme.danger
            }
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: root.clockText
            color: Theme.textPrimary
            font.family: Theme.fontUi
            font.pixelSize: Theme.fontBody
        }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 22
            height: 16
            radius: 4
            color: controlMouse.containsMouse || root.controlCenterOpen
                   ? Theme.surfaceOverlay : "transparent"

            // Two sliders suggest the control center without drawing an icon font.
            Column {
                anchors.centerIn: parent
                spacing: 3
                Rectangle { width: 12; height: 2; radius: 1; color: Theme.textPrimary }
                Rectangle { width: 12; height: 2; radius: 1; color: Theme.textPrimary }
            }

            MouseArea {
                id: controlMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: root.controlCenterRequested()
            }
        }
    }
}
