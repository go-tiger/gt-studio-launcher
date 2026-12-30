import { useState } from 'react';
import { themeFor, webUrl } from '../lib';

type Props = {
  slug: string;
  backgroundUrl: string | null;
  silhouette?: boolean;
};

export default function HeroArt({ slug, backgroundUrl, silhouette = true }: Props) {
  const theme = themeFor(slug);
  const url = webUrl(backgroundUrl);
  const [failed, setFailed] = useState<string | null>(null);
  const image = url && failed !== url ? url : null;

  return (
    <div className="art" aria-hidden="true">
      <div className="art-bg" style={{ background: theme.bg }} />
      {image ? (
        <img className="art-img" src={image} alt="" onError={() => setFailed(image)} />
      ) : (
        silhouette && (
          <svg viewBox="0 0 1100 620" preserveAspectRatio="xMidYMax slice">
            <path
              d="M0 620V420h90v-50h70v-70h110v60h80v-100h100v80h130v-60h90v-90h120v70h100v-40h110v90h100v-70h110v230z"
              fill="#0a1020"
              opacity=".55"
            />
            <path
              d="M0 620V520h110v-40h90v-60h120v50h100v-80h140v70h120v-50h100v-90h110v80h90v-40h120v110h-20v130z"
              fill="#04060c"
              opacity=".9"
            />
            {[
              [300, 330, 0.9],
              [318, 348, 0.6],
              [780, 300, 0.8],
              [930, 380, 0.7],
              [620, 420, 0.5],
            ].map(([x, y, o]) => (
              <rect key={`${x}-${y}`} x={x} y={y} width="18" height="18" fill={theme.glow} opacity={o} />
            ))}
          </svg>
        )
      )}
    </div>
  );
}
