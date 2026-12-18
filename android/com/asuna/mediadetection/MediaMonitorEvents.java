package com.asuna.mediadetection;

import android.content.Context;
import android.content.SharedPreferences;
import android.media.session.MediaSession;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.Map;

/** Persists bounded start/end events independently of the service lifecycle. */
final class MediaMonitorEvents {
    private static final String PREFS = "media_monitor";
    private static final int MAX_EVENTS = 500;

    private MediaMonitorEvents() {}

    private static SharedPreferences prefs(Context context) {
        return context.getApplicationContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    static int queued(Context context) throws Exception {
        return new JSONArray(prefs(context).getString("events", "[]")).length();
    }

    static boolean overflow(Context context) {
        return prefs(context).getBoolean("overflow", false);
    }

    static String drain(Context context) throws Exception {
        SharedPreferences store = prefs(context);
        JSONArray queue = new JSONArray(store.getString("events", "[]"));
        String result = new JSONObject().put("events", queue)
            .put("overflow", store.getBoolean("overflow", false)).toString();
        if (!store.edit().putString("events", "[]").putBoolean("overflow", false).commit()) {
            throw new IllegalStateException("Could not persist drained queue");
        }
        return result;
    }

    static void record(Context context, Map<MediaSession.Token, JSONObject> previous,
                       Map<MediaSession.Token, JSONObject> current) throws Exception {
        SharedPreferences store = prefs(context);
        JSONArray events = new JSONArray(store.getString("events", "[]"));
        int size = events.length();
        long now = System.currentTimeMillis();
        for (Map.Entry<MediaSession.Token, JSONObject> entry : previous.entrySet()) {
            JSONObject next = current.get(entry.getKey());
            if (next == null || !sameTrack(entry.getValue(), next)) {
                events.put(event("end", now, entry.getValue()));
            }
        }
        for (Map.Entry<MediaSession.Token, JSONObject> entry : current.entrySet()) {
            JSONObject old = previous.get(entry.getKey());
            if (old == null || !sameTrack(old, entry.getValue())) {
                events.put(event("start", now, entry.getValue()));
            }
        }
        if (events.length() != size || events.length() > MAX_EVENTS) {
            boolean overflow = store.getBoolean("overflow", false) || events.length() > MAX_EVENTS;
            JSONArray bounded = new JSONArray();
            for (int i = Math.max(0, events.length() - MAX_EVENTS); i < events.length(); i++) {
                bounded.put(events.get(i));
            }
            if (!store.edit().putString("events", bounded.toString()).putBoolean("overflow", overflow).commit()) {
                throw new IllegalStateException("Could not persist event queue");
            }
        }
    }

    private static boolean sameTrack(JSONObject a, JSONObject b) throws Exception {
        return a.get("title").equals(b.get("title")) && a.get("album").equals(b.get("album"))
            && a.getJSONArray("artists").toString().equals(b.getJSONArray("artists").toString());
    }

    private static JSONObject event(String type, long timestamp, JSONObject session) throws Exception {
        return new JSONObject().put("type", type).put("timestampMs", timestamp)
            .put("session", session);
    }
}
