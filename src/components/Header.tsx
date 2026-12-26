import { Settings } from "lucide-react";
import CarmaMark from "@/components/CarmaMark";

interface HeaderProps {
  onOpenSettings?: () => void;
}

export default function Header({ onOpenSettings }: HeaderProps) {
  return (
    <header className="flex h-14 items-center justify-between gap-2.5 border-b border-border bg-gradient-to-b from-secondary to-card px-4">
      <div className="flex items-center gap-2.5">
        <span className="flex size-7 items-center justify-center overflow-hidden rounded-md">
          <CarmaMark size={28} />
        </span>
        <span className="text-[14px] font-[650] tracking-[0.04em] text-foreground">
          carma<span className="font-extralight">oke</span>
        </span>
      </div>
      {onOpenSettings ? (
        <button
          type="button"
          aria-label="Settings"
          onClick={onOpenSettings}
          className="grid size-8 place-items-center rounded-lg border border-border bg-secondary text-muted-foreground transition-colors hover:border-primary/40 hover:text-foreground"
        >
          <Settings size={16} strokeWidth={1.8} />
        </button>
      ) : null}
    </header>
  );
}
