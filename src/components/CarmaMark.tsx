import logo from "@/assets/carmaoke.png";

export default function CarmaMark({ size = 32 }: { size?: number }) {
  return (
    <img
      src={logo}
      width={size}
      height={size}
      alt="carmaoke"
      className="rounded-md object-cover"
      draggable={false}
    />
  );
}
