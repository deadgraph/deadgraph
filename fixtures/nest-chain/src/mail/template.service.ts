import { Injectable } from '@nestjs/common';

@Injectable()
export class TemplateService {
  render(name: string): string {
    return `Dear ${name}`;
  }
}
