import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';

export function App() {
  const [name, setName] = useState('');

  useEffect(() => {
    invoke<string>('app_name').then(setName);
  }, []);

  return <h1>{name}</h1>;
}
