package com.asuna.mediadetection;

import android.content.Context;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSession;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.HashMap;
import java.util.Map;

/** Shared session identity and serialization for snapshots and the optional monitor. */
final class MediaSessions {
    private static final Map<MediaSession.Token, String> IDS = new HashMap<>();
    private static long nextId;

    private MediaSessions() {}

    // Package names alone are not unique: an app may expose several sessions.
    private static synchronized String sourceId(MediaController controller) {
        MediaSession.Token token = controller.getSessionToken();
        String id = IDS.get(token);
        if (id == null) {
            id = controller.getPackageName() + ":" + ++nextId;
            IDS.put(token, id);
        }
        return id;
    }

    private static Object text(MediaMetadata metadata, String key) {
        if (metadata == null) return JSONObject.NULL;
        CharSequence value = metadata.getText(key);
        return value == null || value.length() == 0 ? JSONObject.NULL : value.toString();
    }

    private static String state(PlaybackState state) {
        if (state == null) return "unknown";
        switch (state.getState()) {
            case PlaybackState.STATE_PLAYING: return "playing";
            case PlaybackState.STATE_PAUSED: return "paused";
            case PlaybackState.STATE_STOPPED: return "stopped";
            case PlaybackState.STATE_BUFFERING:
            case PlaybackState.STATE_CONNECTING:
            case PlaybackState.STATE_FAST_FORWARDING:
            case PlaybackState.STATE_REWINDING:
            case PlaybackState.STATE_SKIPPING_TO_NEXT:
            case PlaybackState.STATE_SKIPPING_TO_PREVIOUS:
            case PlaybackState.STATE_SKIPPING_TO_QUEUE_ITEM: return "changing";
            default: return "unknown";
        }
    }

    static JSONObject session(MediaController controller) throws Exception {
        MediaMetadata metadata = controller.getMetadata();
        Object artist = text(metadata, MediaMetadata.METADATA_KEY_ARTIST);
        JSONArray artists = new JSONArray();
        if (artist != JSONObject.NULL) artists.put(artist);
        return new JSONObject()
            .put("sourceId", sourceId(controller))
            .put("sourceName", JSONObject.NULL)
            .put("state", state(controller.getPlaybackState()))
            .put("title", text(metadata, MediaMetadata.METADATA_KEY_TITLE))
            .put("artists", artists)
            .put("album", text(metadata, MediaMetadata.METADATA_KEY_ALBUM));
    }

    static String snapshot(Context context) {
        try {
            if (!"true".equals(MediaDetectionService.hasAccess(context))) {
                return new JSONObject().put("error", "Notification listener access is not enabled").toString();
            }
            MediaSessionManager manager = (MediaSessionManager) context.getSystemService(Context.MEDIA_SESSION_SERVICE);
            if (manager == null) throw new IllegalStateException("MediaSessionManager unavailable");
            JSONArray sessions = new JSONArray();
            for (MediaController controller : manager.getActiveSessions(MediaDetectionService.component(context))) {
                sessions.put(session(controller));
            }
            return new JSONObject().put("sessions", sessions).toString();
        } catch (Exception e) {
            try { return new JSONObject().put("error", e.toString()).toString(); }
            catch (Exception ignored) { return "{\"error\":\"Android media detection failed\"}"; }
        }
    }
}
