FROM node:26.15.1-alpine3.24@sha256:dd6f241b9c59c6b93629e3b597f4581a834bce342b9834a68cd6cb264abe113f AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm install --global npm@12.2.3 && npm --version && npm ci
COPY . .
RUN npm run build

FROM nginx:1.31.11-alpine3.24@sha256:25a0ee122bb000ec1286aa01f6dd34c8e01fb1a2c730e723398c513093cdc2c8
COPY --from=build /app/dist /usr/share/nginx/html
COPY nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
