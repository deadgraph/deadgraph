import { Button } from '@ws/ui';
import { readFileSync } from 'node:fs';
import { join } from 'path';

export const page = [Button, readFileSync, join];
