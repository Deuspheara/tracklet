@preconcurrency import Shared
import UIKit
import UserNotifications

/// iOS's part of push: the permission, the device's token, and what pressing a notification opens.
/// The shared code registers the token with the server.
@MainActor
final class PushAppDelegate: NSObject, UIApplicationDelegate, @preconcurrency UNUserNotificationCenterDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        PushBridgeKt.pushSupported(platform: .ios, sandbox: usesSandbox)
        // Each time the person is to be asked to allow notifications.
        Task { [weak self] in
            for await _ in PushBridgeKt.pushAsks() {
                self?.ask()
            }
        }
        // What was notified belongs to the person who leaves.
        PushBridgeKt.onSignedOut {
            MainActor.assumeIsolated {
                UNUserNotificationCenter.current().removeAllDeliveredNotifications()
                UNUserNotificationCenter.current().setBadgeCount(0)
            }
        }
        return true
    }

    /// Says how things stand, which may have changed in Settings, and takes a token once allowed.
    func look() {
        Task {
            switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
            case .notDetermined:
                PushBridgeKt.pushPermission(permission: .unasked)
            case .denied:
                PushBridgeKt.pushPermission(permission: .denied)
            default:
                PushBridgeKt.pushPermission(permission: .granted)
                UIApplication.shared.registerForRemoteNotifications()
            }
        }
    }

    private func ask() {
        Task {
            let center = UNUserNotificationCenter.current()
            if await center.notificationSettings().authorizationStatus == .notDetermined {
                _ = try? await center.requestAuthorization(options: [.alert, .badge, .sound])
                look()
            } else if let settings = URL(string: UIApplication.openNotificationSettingsURLString) {
                // Refused before: only Settings can change it.
                await UIApplication.shared.open(settings)
            }
        }
    }

    func application(
        _ application: UIApplication,
        didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data
    ) {
        PushBridgeKt.pushToken(token: deviceToken.map { String(format: "%02x", $0) }.joined())
    }

    /// In front, the app follows the server's changes and shows them itself: only the badge moves.
    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        [.badge]
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse
    ) async {
        guard let url = response.notification.request.content.userInfo["url"] as? String,
              StartKt.isPageLink(address: url)
        else { return }
        _ = StartKt.openLink(address: url)
    }
}

/// Development builds are reached through Apple's sandbox. A build from a store has no profile
/// inside it; one signed for development says so in it.
private var usesSandbox: Bool {
    #if targetEnvironment(simulator)
    return true
    #else
    guard let path = Bundle.main.path(forResource: "embedded", ofType: "mobileprovision"),
          let data = try? Data(contentsOf: URL(fileURLWithPath: path)),
          let text = String(data: data, encoding: .isoLatin1),
          let key = text.range(of: "<key>aps-environment</key>")
    else { return false }
    return text[key.upperBound...].prefix(80).contains("development")
    #endif
}
