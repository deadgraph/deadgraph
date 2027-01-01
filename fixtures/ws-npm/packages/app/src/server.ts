import express from 'express';
import { add, VERSION } from '@ws/core';
import leftPad from 'left-pad';
import { helper } from './helper';

export const app = express();
export const total = add(helper, VERSION.length) + leftPad('1', 2).length;
