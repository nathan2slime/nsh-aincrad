import { MediaDetection } from "nsh-aincrad/native";

export type PlaybackState = "playing" | "paused" | "stopped" | "changing" | "unknown";

export interface MediaSession {
  sourceId: string;
  sourceName: string | null;
  state: PlaybackState;
  title: string | null;
  artists: string[];
  album: string | null;
}

export interface BackgroundMonitorStatus {
  requested: boolean;
  running: boolean;
  stopping: boolean;
  intervalMs: number;
  queued: number;
  overflow: boolean;
  error: string | null;
  sessions: MediaSession[];
}

export interface BackgroundMonitorEvent {
  type: "start" | "end";
  timestampMs: number;
  session: MediaSession;
}

export interface BackgroundMonitorEvents {
  events: BackgroundMonitorEvent[];
  overflow: boolean;
}

function monitorResponse(raw: string): Record<string, unknown> {
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    throw new Error("Invalid background monitor response");
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new Error("Invalid background monitor response");
  }
  return value as Record<string, unknown>;
}

function monitorError(result: Record<string, unknown>): void {
  if (typeof result.error === "string") throw new Error(result.error);
}

/** Requires the android-background-monitor Cargo feature (enabled by default).
 * Requests an Android foreground service; acceptance does not guarantee it is running yet. */
export async function startBackgroundMonitor(intervalMs: number): Promise<void> {
  if (!Number.isSafeInteger(intervalMs) || intervalMs < 1000) {
    throw new RangeError("intervalMs must be a safe integer of at least 1000");
  }
  const result = monitorResponse(await MediaDetection.startBackgroundMonitor(String(intervalMs)));
  monitorError(result);
  if (result.accepted !== true) throw new Error("Invalid background monitor start response");
}

export async function stopBackgroundMonitor(): Promise<void> {
  const result = monitorResponse(await MediaDetection.stopBackgroundMonitor());
  monitorError(result);
  if (result.stopped !== true) throw new Error("Invalid background monitor stop response");
}

export async function getBackgroundMonitorStatus(): Promise<BackgroundMonitorStatus> {
  const result = monitorResponse(await MediaDetection.getBackgroundMonitorStatus());
  if (!("requested" in result)) monitorError(result);
  if (
    typeof result.requested !== "boolean" ||
    typeof result.running !== "boolean" ||
    typeof result.stopping !== "boolean" ||
    !Number.isSafeInteger(result.intervalMs) ||
    (result.intervalMs as number) < 0 ||
    !Number.isSafeInteger(result.queued) ||
    (result.queued as number) < 0 ||
    typeof result.overflow !== "boolean" ||
    (result.error !== null && typeof result.error !== "string") ||
    !Array.isArray(result.sessions)
  ) {
    throw new Error("Invalid background monitor status response");
  }
  return result as unknown as BackgroundMonitorStatus;
}

/** Drains the persisted queue; overflow indicates that older events were discarded. */
export async function drainBackgroundMonitorEvents(): Promise<BackgroundMonitorEvents> {
  const result = monitorResponse(await MediaDetection.drainBackgroundMonitorEvents());
  monitorError(result);
  const validSession = (value: unknown): boolean => {
    if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
    const session = value as Record<string, unknown>;
    const nullableString = (item: unknown) => item === null || typeof item === "string";
    return (
      typeof session.sourceId === "string" &&
      nullableString(session.sourceName) &&
      ["playing", "paused", "stopped", "changing", "unknown"].includes(session.state as string) &&
      nullableString(session.title) &&
      nullableString(session.album) &&
      Array.isArray(session.artists) &&
      session.artists.every((artist: unknown) => typeof artist === "string")
    );
  };
  if (
    typeof result.overflow !== "boolean" ||
    !Array.isArray(result.events) ||
    !result.events.every((event: unknown) => {
      if (typeof event !== "object" || event === null || Array.isArray(event)) return false;
      const entry = event as Record<string, unknown>;
      return (
        (entry.type === "start" || entry.type === "end") &&
        Number.isSafeInteger(entry.timestampMs) &&
        (entry.timestampMs as number) >= 0 &&
        validSession(entry.session)
      );
    })
  )
    throw new Error("Invalid background monitor events response");
  return result as unknown as BackgroundMonitorEvents;
}

/** Returns the current media sessions, or rejects when detection is unavailable. */
export async function getMediaSessions(): Promise<MediaSession[]> {
  const result = JSON.parse(await MediaDetection.snapshot()) as {
    sessions?: MediaSession[];
    error?: string;
  };
  if (result.error) throw new Error(result.error);
  if (!result.sessions) throw new Error("Invalid media detection response");
  return result.sessions;
}

export interface MediaMonitorOptions {
  /** Delay in milliseconds after each completed poll. Defaults to 1000. */
  intervalMs?: number;
  onSnapshot?: (sessions: MediaSession[]) => void | Promise<void>;
  onStart: (session: MediaSession) => void | Promise<void>;
  onEnd: (session: MediaSession) => void | Promise<void>;
  onError: (error: unknown) => void | Promise<void>;
}

/**
 * Starts polling immediately and returns an idempotent cancellation function.
 * Each monitor serializes snapshots and callbacks, then waits intervalMs before
 * polling again. Cancellation clears the timer and suppresses subsequent events;
 * it cannot abort a native request or callback already in progress and does not
 * emit end events. Separate monitors operate independently.
 *
 * Sessions are keyed by sourceId, which must be unique in each snapshot. Playing
 * starts a session; pause, stop, or disappearance ends it. A track change ends
 * the old track before starting the new one. Track identity is the available
 * title, artists and album, so identical metadata cannot distinguish two tracks.
 * Metadata changes can therefore also look like track changes. Changing and
 * unknown states preserve the last playing track until a definitive snapshot.
 * Snapshot errors (including duplicate source IDs) preserve the previous state
 * and are reported to onError before retrying. Callback errors are also reported
 * without retrying the event; errors from onError are logged and polling continues.
 */
export function monitorMediaSessions(options: MediaMonitorOptions): () => void {
  const intervalMs = options.intervalMs ?? 1000;
  if (!Number.isFinite(intervalMs) || intervalMs <= 0 || intervalMs > 2147483647) {
    throw new RangeError("intervalMs must be a positive finite timer delay");
  }

  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let active = new Map<string, MediaSession>();

  const reportError = async (error: unknown) => {
    if (stopped) return;
    try {
      await options.onError(error);
    } catch (reportingError) {
      console.error("Media monitor error handler failed", reportingError);
    }
  };

  const emit = async (callback: MediaMonitorOptions["onStart"], session: MediaSession) => {
    if (stopped) return;
    try {
      await callback(session);
    } catch (error) {
      await reportError(error);
    }
  };

  const poll = async () => {
    try {
      const sessions = await getMediaSessions();
      if (stopped) return;
      const current = new Map<string, MediaSession>();
      for (const session of sessions) {
        if (current.has(session.sourceId))
          throw new Error(`Duplicate media source ID: ${session.sourceId}`);
        current.set(session.sourceId, session);
      }
      if (options.onSnapshot) {
        try {
          await options.onSnapshot(sessions);
        } catch (error) {
          await reportError(error);
        }
        if (stopped) return;
      }

      const next = new Map<string, MediaSession>();
      for (const [id, session] of current) {
        if (session.state === "playing") next.set(id, session);
        else if ((session.state === "changing" || session.state === "unknown") && active.has(id)) {
          next.set(id, active.get(id)!);
        }
      }
      const sameTrack = (a: MediaSession, b: MediaSession) =>
        a.title === b.title &&
        a.album === b.album &&
        a.artists.length === b.artists.length &&
        a.artists.every((artist, index) => artist === b.artists[index]);
      const previous = active;
      active = next;
      for (const [id, session] of previous) {
        const replacement = next.get(id);
        if (!replacement || !sameTrack(session, replacement)) await emit(options.onEnd, session);
      }
      for (const [id, session] of next) {
        const old = previous.get(id);
        if (!old || !sameTrack(old, session)) await emit(options.onStart, session);
      }
    } catch (error) {
      await reportError(error);
    } finally {
      if (!stopped) timer = setTimeout(poll, intervalMs);
    }
  };

  void poll();
  return () => {
    stopped = true;
    if (timer !== undefined) clearTimeout(timer);
    active.clear();
  };
}

/** Checks whether the Android notification listener is enabled. */
export async function hasNotificationAccess(): Promise<boolean> {
  const result = JSON.parse(await MediaDetection.notificationAccess()) as {
    access?: boolean;
    error?: string;
  };
  if (result.error) throw new Error(result.error);
  if (typeof result.access !== "boolean") throw new Error("Invalid notification access response");
  return result.access;
}

/** Opens Android settings; the user must grant access and return to the app. */
export async function openNotificationSettings(): Promise<void> {
  const result = JSON.parse(await MediaDetection.openNotificationSettings()) as {
    error?: string;
    ok?: boolean;
  };
  if (result.error) throw new Error(result.error);
  if (!result.ok) throw new Error("Invalid notification settings response");
}
