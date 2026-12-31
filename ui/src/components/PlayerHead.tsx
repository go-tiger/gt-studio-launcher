import { useEffect, useState } from 'react';
import { initialOf } from '../lib';

type Props = {
  uuid: string;
  name: string;
  className: string;
  size: number;
};

export default function PlayerHead({ uuid, name, className, size }: Props) {
  const [failed, setFailed] = useState(false);
  const id = uuid.replace(/-/g, '').toLowerCase();

  useEffect(() => {
    setFailed(false);
  }, [id]);

  if (failed || !/^[0-9a-f]{32}$/.test(id)) {
    return <span className={className}>{initialOf(name)}</span>;
  }

  return (
    <span className={className}>
      <img
        className="head-img"
        src={`https://cravatar.eu/helmavatar/${id}/${size}.png`}
        alt=""
        width={size}
        height={size}
        draggable={false}
        onError={() => setFailed(true)}
      />
    </span>
  );
}
