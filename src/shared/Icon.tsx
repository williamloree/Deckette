import { icons } from "lucide-react";

export const iconNames = Object.keys(icons) as (keyof typeof icons)[];

export function Icon({ name, className }: { name: string; className?: string }) {
  const C = icons[name as keyof typeof icons] ?? icons.Square;
  return <C className={className} aria-hidden />;
}
