import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { getSettings, saveSettings } from "@/lib/backend";
import type { AppSettings } from "@/lib/types";

interface SettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const BROWSER_OPTIONS = [
  { value: "firefox", label: "Firefox" },
  { value: "chrome", label: "Chrome" },
  { value: "chromium", label: "Chromium" },
  { value: "brave", label: "Brave" },
  { value: "", label: "None (anonymous)" },
];

export default function SettingsDialog({ open, onOpenChange }: SettingsDialogProps) {
  const [settings, setSettings] = useState<AppSettings>({ openrouterApiKey: "", ytdlpCookiesBrowser: "firefox" });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setError(null);
    setBusy(false);
    setLoading(true);
    getSettings()
      .then((loaded) => {
        if (!cancelled) setSettings(loaded);
      })
      .catch((err) => {
        if (!cancelled) {
          setError(typeof err === "string" ? err : err instanceof Error ? err.message : "Could not load settings");
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open]);

  const handleSave = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const saved = await saveSettings(settings.openrouterApiKey, settings.ytdlpCookiesBrowser);
      setSettings(saved);
      onOpenChange(false);
    } catch (err) {
      setError(typeof err === "string" ? err : err instanceof Error ? err.message : "Could not save settings");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogTitle>Settings</DialogTitle>
        <DialogDescription>Configure transcription and YouTube access.</DialogDescription>
        <div className="mt-5 flex flex-col gap-4">
          <div className="flex flex-col gap-2">
            <label htmlFor="openrouter-api-key" className="text-sm font-medium">
              OpenRouter API key
            </label>
            <Input
              id="openrouter-api-key"
              type="password"
              autoComplete="off"
              value={settings.openrouterApiKey}
              disabled={loading}
              onChange={(event) => {
                setSettings({ ...settings, openrouterApiKey: event.target.value });
                if (error) setError(null);
              }}
              placeholder="sk-or-..."
            />
            <p className="text-xs text-muted-foreground">Used to transcribe lyrics after separation.</p>
          </div>
          <div className="flex flex-col gap-2">
            <label htmlFor="ytdlp-cookies-browser" className="text-sm font-medium">
              YouTube cookies from browser
            </label>
            <select
              id="ytdlp-cookies-browser"
              value={settings.ytdlpCookiesBrowser}
              disabled={loading}
              onChange={(event) => setSettings({ ...settings, ytdlpCookiesBrowser: event.target.value })}
              className="flex h-10 w-full rounded-md border border-input bg-background pl-3 pr-2 py-0 text-sm leading-9 text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50"
            >
              {BROWSER_OPTIONS.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
            <p className="text-xs text-muted-foreground">
              Lets YouTube import access private or account-only videos. Choose None to stay anonymous.
            </p>
          </div>
          {error ? <p className="text-xs text-destructive">{error}</p> : null}
        </div>
        <div className="mt-6 flex justify-end gap-2">
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button disabled={busy || loading} onClick={() => void handleSave()}>
            Save
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
