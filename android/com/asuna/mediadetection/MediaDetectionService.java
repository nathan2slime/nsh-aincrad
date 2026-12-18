package com.asuna.mediadetection;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.provider.Settings;
import android.service.notification.NotificationListenerService;

public final class MediaDetectionService extends NotificationListenerService {
    static ComponentName component(Context context) {
        return new ComponentName(context, MediaDetectionService.class);
    }

    public static String hasAccess(Context context) {
        String enabled = Settings.Secure.getString(context.getContentResolver(), "enabled_notification_listeners");
        if (enabled != null) {
            for (String entry : enabled.split(":")) {
                if (component(context).equals(ComponentName.unflattenFromString(entry))) return "true";
            }
        }
        return "false";
    }

    public static String openSettings(Context context) {
        try {
            Intent intent = new Intent("android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS");
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            context.startActivity(intent);
            return "ok";
        } catch (RuntimeException e) {
            return e.toString();
        }
    }

    public static String snapshot(Context context) {
        return MediaSessions.snapshot(context);
    }
}
