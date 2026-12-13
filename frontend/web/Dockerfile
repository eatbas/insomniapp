FROM node:26.15.0-alpine3.24@sha256:5ad993aa6dbdfde1ee44f2e9d3cfba127e9985815965d4269b7ade77b54a8392 AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm install --global npm@12.2.3 && npm --version && npm ci
COPY . .
RUN npm run build

FROM nginx:1.31.11-alpine3.24@sha256:05bbdd396baa23e1a0d84ea5d8794b5fc2ff3f1039570159041fd859d7fec96e
COPY --from=build /app/dist /usr/share/nginx/html
COPY nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
