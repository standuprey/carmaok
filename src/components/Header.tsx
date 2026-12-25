import CarmaMark from "@/components/CarmaMark";

export default function Header() {
  return (
    <header className="flex h-14 items-center gap-2.5 border-b border-border bg-gradient-to-b from-secondary to-card px-4">
      <span className="flex size-7 items-center justify-center overflow-hidden rounded-md">
        <CarmaMark size={28} />
      </span>
      <span className="text-[17px] font-extralight tracking-[0.08em] text-foreground">carmaok</span>
    </header>
  );
}
