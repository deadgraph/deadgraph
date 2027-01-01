import { Injectable } from '@nestjs/common';

@Injectable()
export class ByTypeService {
  hello(): string {
    return 'hi';
  }
}
