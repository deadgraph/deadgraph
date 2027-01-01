import { Injectable } from '@nestjs/common';
import { formatDate } from './utils/date';

@Injectable()
export class AppService {
  greet(): string {
    return `hello ${formatDate(new Date())}`;
  }
}
