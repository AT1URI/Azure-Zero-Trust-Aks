import http from "k6/http";
import { check, sleep } from "k6";

export const options = {
  stages: [
    { duration: "15s", target: 50 },
    { duration: "30s", target: 200 },
    { duration: "15s", target: 0 },
  ],
  thresholds: {
    http_req_failed: ["rate<0.005"],
    http_req_duration: ["p(95)<25", "p(99)<60"],
  },
};

const BASE_URL = __ENV.BASE_URL || "http://localhost:8080";

export default function () {
  const health = http.get(`${BASE_URL}/readyz`);
  check(health, { "readyz 200": (r) => r.status === 200 });

  const list = http.get(`${BASE_URL}/api/v1/workloads`);
  check(list, { "workloads 200": (r) => r.status === 200 });

  sleep(0.05);
}
