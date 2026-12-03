// Кнопка «Весь матч на карте» (окно «Рой») у выбранного игрока в анализе матча. Окно и three.js грузятся только по нажатию.
import { lazy, Suspense, useState } from "react";
import { createPortal } from "react-dom";
import { tr } from "../../i18n";
import "./button.css";

const SwarmModal = lazy(() => import("./SwarmModal"));

export default function SwarmButton(props) {
  const [open, setOpen] = useState(false);
  if (!props.demoPath || !props.steamid) return null;
  return (
    <>
      <button type="button" className="swm-btn" onClick={() => setOpen(true)}
        title={tr("Все раунды игрока разом на 3D-карте: куда ходил, где убивал и где умирал")}>
        <svg className="swm-btn__ic" viewBox="0 0 24 24" aria-hidden="true">
          <path className="swm-btn__map" d="M3 6.5l5.5-2.5 7 2.5L21 4v13.5L15.5 20l-7-2.5L3 20z" />
          <path className="swm-btn__t" d="M5.5 15.5c2-1 2.5-4 5-4.5s3 1.5 5 0" />
          <path className="swm-btn__ct" d="M18.5 7.5c-1.5 1-1 3.5-3.5 4s-3-.5-5 1.5" />
          <circle cx="15.5" cy="11" r="1.4" />
        </svg>
        <span className="swm-btn__txt">
          <b>{tr("Весь матч на карте")}</b>
          <small>{tr("все раунды разом в 3D")}</small>
        </span>
        <i className="swm-btn__go" aria-hidden="true">→</i>
      </button>
      {open && createPortal(
        <Suspense fallback={null}>
          <SwarmModal {...props} onClose={() => setOpen(false)} />
        </Suspense>,
        document.querySelector(".app") || document.body,
      )}
    </>
  );
}
