import { Star } from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { t } from "@/i18n";
import { type Favorite, useFavorites, useToggleFavorite } from "./store";

export function FavoriteButton({ kind, id, label }: Favorite) {
  const starred = useFavorites().some((f) => f.id === id);
  const toggle = useToggleFavorite();
  return (
    <IconButton
      label={starred ? t("chrome.favorite.remove") : t("chrome.favorite.add")}
      aria-pressed={starred}
      onClick={() => toggle({ kind, id, label })}
    >
      <Star size={15} className={starred ? "fill-current text-warn" : ""} />
    </IconButton>
  );
}
